//! Applies themes to the display and watches the system's preference.

use std::{
    cell::{Cell, RefCell},
    process::Command,
    rc::Rc,
};

use gtk::{gdk, gio, glib, prelude::*};
use handlescout_theme::{Appearance, Scheme, Tokens, css, resolve};

const NAMESPACE: &str = "org.freedesktop.appearance";
const KEY: &str = "color-scheme";

pub struct ThemeRuntime {
    provider: gtk::CssProvider,
    settings: gtk::Settings,
    system: Cell<Scheme>,
    appearance: RefCell<Appearance>,
    /// Kept alive so that changes keep arriving.
    portal: RefCell<Option<gio::DBusProxy>>,
}

impl ThemeRuntime {
    pub fn install(display: &gdk::Display, appearance: Appearance) -> Rc<Self> {
        let settings = gtk::Settings::for_display(display);
        let provider = gtk::CssProvider::new();
        gtk::style_context_add_provider_for_display(
            display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        // Read before we change the setting ourselves.
        let fallback = desktop_scheme(&settings);
        let this = Rc::new(Self {
            provider,
            settings,
            system: Cell::new(fallback),
            appearance: RefCell::new(appearance),
            portal: RefCell::default(),
        });
        this.watch_portal();
        this.render();
        this
    }

    pub fn appearance(&self) -> Appearance {
        self.appearance.borrow().clone()
    }

    pub fn tokens(&self, appearance: &Appearance) -> Tokens {
        resolve(appearance, self.system.get())
    }

    pub fn apply(&self, appearance: Appearance) {
        *self.appearance.borrow_mut() = appearance;
        self.render();
    }

    fn render(&self) {
        let tokens = self.tokens(&self.appearance.borrow());
        self.settings
            .set_gtk_application_prefer_dark_theme(tokens.scheme == Scheme::Dark);
        self.provider.load_from_string(&css(&tokens));
    }

    /// The XDG settings portal, present on GNOME, KDE and others.
    fn watch_portal(self: &Rc<Self>) {
        let Ok(proxy) = gio::DBusProxy::for_bus_sync(
            gio::BusType::Session,
            gio::DBusProxyFlags::NONE,
            None,
            "org.freedesktop.portal.Desktop",
            "/org/freedesktop/portal/desktop",
            "org.freedesktop.portal.Settings",
            gio::Cancellable::NONE,
        ) else {
            return;
        };
        let reply = proxy.call_sync(
            "Read",
            Some(&(NAMESPACE, KEY).to_variant()),
            gio::DBusCallFlags::NONE,
            500,
            gio::Cancellable::NONE,
        );
        if let Some(scheme) = reply.ok().and_then(|r| portal_scheme(&r.child_value(0))) {
            self.system.set(scheme);
        }
        let weak = Rc::downgrade(self);
        proxy.connect_local("g-signal", false, move |values| {
            let signal = values.get(2)?.get::<String>().ok()?;
            let parameters = values.get(3)?.get::<glib::Variant>().ok()?;
            let ours = signal == "SettingChanged"
                && parameters.child_value(0).str() == Some(NAMESPACE)
                && parameters.child_value(1).str() == Some(KEY);
            if ours {
                let scheme = portal_scheme(&parameters.child_value(2));
                if let (Some(this), Some(scheme)) = (weak.upgrade(), scheme) {
                    this.system.set(scheme);
                    this.render();
                }
            }
            None
        });
        *self.portal.borrow_mut() = Some(proxy);
    }
}

fn portal_scheme(value: &glib::Variant) -> Option<Scheme> {
    // The portal wraps the number in one or two variants.
    let mut value = value.clone();
    while let Some(inner) = value.as_variant() {
        value = inner;
    }
    match value.get::<u32>()? {
        1 => Some(Scheme::Dark),
        2 => Some(Scheme::Light),
        _ => None,
    }
}

fn output(program: &str, arguments: &[&str]) -> String {
    Command::new(program)
        .args(arguments)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

/// Used where there is no portal. Read once at startup.
fn desktop_scheme(settings: &gtk::Settings) -> Scheme {
    let dark = if cfg!(target_os = "macos") {
        output("defaults", &["read", "-g", "AppleInterfaceStyle"]).contains("Dark")
    } else if cfg!(target_os = "windows") {
        output(
            "reg",
            &[
                "query",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
                "/v",
                "AppsUseLightTheme",
            ],
        )
        .contains("0x0")
    } else {
        // Xfce and similar name their dark themes, for example "Kali-Dark".
        settings.is_gtk_application_prefer_dark_theme()
            || settings
                .gtk_theme_name()
                .is_some_and(|name| name.to_lowercase().contains("dark"))
    };
    if dark { Scheme::Dark } else { Scheme::Light }
}
