//! The appearance section of Settings. Changes preview on Apply and are saved.

use std::{collections::BTreeMap, rc::Rc};

use gtk::{gdk, glib, prelude::*};
use handlescout_theme::{Appearance, Color, ColorRole, Density, presets};

use crate::{Services, theme_runtime::ThemeRuntime};

pub struct AppearanceSection {
    pub root: gtk::Box,
    services: Rc<Services>,
    theme: Rc<ThemeRuntime>,
    status: gtk::Label,
    preset: gtk::DropDown,
    density: gtk::DropDown,
    font: gtk::Entry,
    size: gtk::SpinButton,
    radius: gtk::SpinButton,
    colors: Vec<(ColorRole, gtk::ColorDialogButton)>,
}

fn label(text: &str, class: &str) -> gtk::Label {
    let label = gtk::Label::builder().label(text).xalign(0.0).build();
    label.add_css_class(class);
    label
}

fn title(role: ColorRole) -> &'static str {
    match role {
        ColorRole::Primary => "Primary",
        ColorRole::Accent => "Accent",
        ColorRole::Background => "Background",
        ColorRole::Surface => "Surface",
        ColorRole::Text => "Text",
        ColorRole::Border => "Border",
    }
}

fn to_rgba(color: Color) -> gdk::RGBA {
    let part = |c: u8| f32::from(c) / 255.0;
    gdk::RGBA::new(part(color.r), part(color.g), part(color.b), 1.0)
}

fn from_rgba(rgba: gdk::RGBA) -> Color {
    // Clamped first, so the cast cannot lose more than rounding.
    let part = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color {
        r: part(rgba.red()),
        g: part(rgba.green()),
        b: part(rgba.blue()),
    }
}

impl AppearanceSection {
    pub fn new(services: Rc<Services>, theme: Rc<ThemeRuntime>, status: gtk::Label) -> Rc<Self> {
        let names = presets::ALL.map(|(_, name)| name);
        let preset = gtk::DropDown::from_strings(&names);
        let density = gtk::DropDown::from_strings(&["Compact", "Comfortable", "Spacious"]);
        let font = gtk::Entry::builder()
            .placeholder_text("Default font")
            .build();
        let size = gtk::SpinButton::with_range(10.0, 22.0, 1.0);
        let radius = gtk::SpinButton::with_range(0.0, 16.0, 1.0);

        let grid = gtk::Grid::builder()
            .row_spacing(8)
            .column_spacing(12)
            .build();
        grid.add_css_class("card");
        let fields: [(&str, &gtk::Widget); 5] = [
            ("Theme", preset.upcast_ref()),
            ("Density", density.upcast_ref()),
            ("Font family", font.upcast_ref()),
            ("Font size", size.upcast_ref()),
            ("Corner radius", radius.upcast_ref()),
        ];
        for (row, (name, widget)) in (0..).zip(fields) {
            grid.attach(&label(name, "cell"), 0, row, 1, 1);
            grid.attach(widget, 1, row, 1, 1);
        }
        let dialog = gtk::ColorDialog::builder().with_alpha(false).build();
        let colors: Vec<_> = (0..)
            .zip(ColorRole::ALL)
            .map(|(row, role)| {
                let button = gtk::ColorDialogButton::new(Some(dialog.clone()));
                grid.attach(&label(title(role), "cell"), 2, row, 1, 1);
                grid.attach(&button, 3, row, 1, 1);
                (role, button)
            })
            .collect();

        let apply = gtk::Button::with_label("Apply appearance");
        apply.add_css_class("primary");
        let reset = gtk::Button::with_label("Reset to theme defaults");
        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        actions.append(&apply);
        actions.append(&reset);
        let root = gtk::Box::new(gtk::Orientation::Vertical, 12);
        root.append(&label("Appearance", "entry-title"));
        root.append(&grid);
        root.append(&actions);

        let this = Rc::new(Self {
            root,
            services,
            theme,
            status,
            preset,
            density,
            font,
            size,
            radius,
            colors,
        });
        this.show(&this.theme.appearance());

        let weak = Rc::downgrade(&this);
        // Choosing another theme shows that theme's own colours.
        this.preset.connect_selected_notify(move |_| {
            if let Some(this) = weak.upgrade() {
                let chosen = Appearance {
                    preset: this.preset_id(),
                    ..Appearance::default()
                };
                this.show_colors(&chosen);
            }
        });
        let weak = Rc::downgrade(&this);
        apply.connect_clicked(move |_| {
            if let Some(this) = weak.upgrade() {
                this.commit(this.read());
            }
        });
        let weak = Rc::downgrade(&this);
        reset.connect_clicked(move |_| {
            if let Some(this) = weak.upgrade() {
                let clean = Appearance {
                    preset: this.preset_id(),
                    ..Appearance::default()
                };
                this.show(&clean);
                this.commit(clean);
            }
        });
        this
    }

    fn preset_id(&self) -> String {
        usize::try_from(self.preset.selected())
            .ok()
            .and_then(|i| presets::ALL.get(i))
            .map_or("system", |(id, _)| id)
            .to_owned()
    }

    fn show(&self, appearance: &Appearance) {
        let position = |found: Option<usize>| found.and_then(|i| u32::try_from(i).ok());
        let preset = presets::ALL
            .iter()
            .position(|(id, _)| *id == appearance.preset);
        self.preset.set_selected(position(preset).unwrap_or(0));
        let density = Density::ALL.iter().position(|d| *d == appearance.density);
        self.density.set_selected(position(density).unwrap_or(1));
        let tokens = self.theme.tokens(appearance);
        self.font
            .set_text(appearance.font_family.as_deref().unwrap_or_default());
        self.size.set_value(f64::from(tokens.typography.size));
        self.radius.set_value(f64::from(tokens.radius));
        self.show_colors(appearance);
    }

    fn show_colors(&self, appearance: &Appearance) {
        let tokens = self.theme.tokens(appearance);
        for (role, button) in &self.colors {
            button.set_rgba(&to_rgba(tokens.color(*role)));
        }
    }

    /// Only values that differ from the theme are stored as overrides.
    fn read(&self) -> Appearance {
        let preset = self.preset_id();
        let base = self.theme.tokens(&Appearance {
            preset: preset.clone(),
            ..Appearance::default()
        });
        let colors: BTreeMap<_, _> = self
            .colors
            .iter()
            .map(|(role, button)| (*role, from_rgba(button.rgba())))
            .filter(|(role, color)| base.color(*role) != *color)
            .collect();
        let number = |spin: &gtk::SpinButton| u8::try_from(spin.value_as_int()).ok();
        let font = self.font.text().trim().to_owned();
        Appearance {
            preset,
            colors,
            font_family: (!font.is_empty()).then_some(font),
            font_size: number(&self.size).filter(|s| *s != base.typography.size),
            density: usize::try_from(self.density.selected())
                .ok()
                .and_then(|i| Density::ALL.get(i).copied())
                .unwrap_or_default(),
            radius: number(&self.radius).filter(|r| *r != base.radius),
        }
    }

    fn commit(&self, appearance: Appearance) {
        self.theme.apply(appearance.clone());
        let store = self.services.appearance.clone();
        let task = self
            .services
            .runtime
            .spawn(async move { store.save_appearance(appearance).await });
        let status = self.status.clone();
        glib::spawn_future_local(async move {
            match task.await {
                Ok(Ok(())) => status.set_label("Appearance saved"),
                Ok(Err(error)) => status.set_label(&format!("Applied but not saved: {error}")),
                Err(error) => status.set_label(&format!("Applied but not saved: {error}")),
            }
        });
    }
}
