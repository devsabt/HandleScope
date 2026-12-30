//! The custom title bar. All per-OS window decoration choices live here.

use gtk::prelude::*;

pub fn build(window: &gtk::ApplicationWindow) -> gtk::HeaderBar {
    let header = gtk::HeaderBar::new();
    header.add_css_class("app-header");
    let title = gtk::Label::new(Some("Handlescout"));
    title.add_css_class("app-title");
    header.set_title_widget(Some(&title));
    controls(window, &header);
    header
}

/// macOS keeps its native buttons, placed by the system at the top left.
#[cfg(target_os = "macos")]
fn controls(_window: &gtk::ApplicationWindow, header: &gtk::HeaderBar) {
    header.set_use_native_controls(true);
}

#[cfg(not(target_os = "macos"))]
fn controls(window: &gtk::ApplicationWindow, header: &gtk::HeaderBar) {
    header.set_show_title_buttons(false);
    let button = |icon: &str, action: &str, label: &str| {
        let button = gtk::Button::builder()
            .icon_name(icon)
            .action_name(action)
            .tooltip_text(label)
            .valign(gtk::Align::Center)
            .build();
        button.add_css_class("window-control");
        button.update_property(&[gtk::accessible::Property::Label(label)]);
        button
    };
    let close = button("window-close-symbolic", "window.close", "Close");
    close.add_css_class("close");
    let maximize = button(
        "window-maximize-symbolic",
        "window.toggle-maximized",
        "Maximize",
    );
    let minimize = button("window-minimize-symbolic", "window.minimize", "Minimize");
    window.connect_maximized_notify({
        let maximize = maximize.clone();
        move |window| {
            let (icon, label) = if window.is_maximized() {
                ("window-restore-symbolic", "Restore")
            } else {
                ("window-maximize-symbolic", "Maximize")
            };
            maximize.set_icon_name(icon);
            maximize.set_tooltip_text(Some(label));
            maximize.update_property(&[gtk::accessible::Property::Label(label)]);
        }
    });
    // pack_end fills from the right edge inward.
    header.pack_end(&close);
    header.pack_end(&maximize);
    header.pack_end(&minimize);
}
