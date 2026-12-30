use gtk::prelude::*;

fn message(title: &str, body: &str) -> gtk::Box {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 8);
    page.set_valign(gtk::Align::Center);
    page.set_halign(gtk::Align::Center);
    let heading = gtk::Label::new(Some(title));
    heading.add_css_class("page-title");
    let text = gtk::Label::builder()
        .label(body)
        .wrap(true)
        .max_width_chars(52)
        .justify(gtk::Justification::Center)
        .build();
    text.add_css_class("muted");
    page.append(&heading);
    page.append(&text);
    page
}

pub fn placeholder(title: &str) -> gtk::Box {
    message(title, "This screen is not built yet.")
}

pub fn about() -> gtk::Box {
    message(
        concat!("Handlescout ", env!("CARGO_PKG_VERSION")),
        "Finds consistent usernames across platforms. “Likely available” means \
         no account was found; only the platform can confirm that you can register it.",
    )
}
