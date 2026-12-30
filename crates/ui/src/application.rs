use std::rc::Rc;

use gtk::{gdk, glib, prelude::*};

use crate::{Services, window};

const APP_ID: &str = "app.handlescout.Handlescout";

pub fn run(services: Services) -> glib::ExitCode {
    let app = gtk::Application::builder().application_id(APP_ID).build();
    let services = Rc::new(services);
    app.connect_startup(|_| load_style());
    app.connect_activate(move |app| match app.active_window() {
        Some(window) => window.present(),
        None => window::build(app, Rc::clone(&services)).present(),
    });
    // Command-line arguments belong to the binary, not to GTK.
    app.run_with_args::<&str>(&[])
}

fn load_style() {
    let Some(display) = gdk::Display::default() else {
        return;
    };
    gtk::Settings::for_display(&display).set_gtk_application_prefer_dark_theme(true);
    let provider = gtk::CssProvider::new();
    provider.load_from_string(include_str!("../resources/style.css"));
    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}
