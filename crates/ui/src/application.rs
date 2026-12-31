use std::{cell::RefCell, rc::Rc};

use gtk::{gdk, glib, prelude::*};

use crate::{Services, theme_runtime::ThemeRuntime, window};

const APP_ID: &str = "app.handlescout.Handlescout";

pub fn run(services: Services) -> glib::ExitCode {
    let app = gtk::Application::builder().application_id(APP_ID).build();
    let services = Rc::new(services);
    let theme: Rc<RefCell<Option<Rc<ThemeRuntime>>>> = Rc::default();
    app.connect_startup({
        let (theme, services) = (Rc::clone(&theme), Rc::clone(&services));
        move |_| {
            gtk::Window::set_default_icon_name(APP_ID);
            if let Some(display) = gdk::Display::default() {
                let appearance = services.initial_appearance.clone();
                *theme.borrow_mut() = Some(ThemeRuntime::install(&display, appearance));
            }
        }
    });
    app.connect_activate(
        move |app| match (app.active_window(), theme.borrow().as_ref()) {
            (Some(window), _) => window.present(),
            (None, Some(theme)) => window::build(app, Rc::clone(&services), theme).present(),
            // Without a display there is nothing to show.
            (None, None) => app.quit(),
        },
    );
    // Command-line arguments belong to the binary, not to GTK.
    app.run_with_args::<&str>(&[])
}
