//! Widgets only. Behaviour lives in the controller.

use gtk::prelude::*;
use handlescout_domain::enums::Platform;

use crate::components::PlatformPicker;

pub struct BulkCheckerView {
    pub root: gtk::ScrolledWindow,
    pub choose: gtk::Button,
    pub lowercase: gtk::CheckButton,
    pub summary: gtk::Label,
    pub preview: gtk::StringList,
    pub picker: PlatformPicker,
    pub start: gtk::Button,
    /// The controller appends the session panel here.
    pub page: gtk::Box,
}

fn row(children: &[&gtk::Widget]) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    children.iter().for_each(|child| row.append(*child));
    row
}

fn label(text: &str, class: &str) -> gtk::Label {
    let label = gtk::Label::builder()
        .label(text)
        .xalign(0.0)
        .wrap(true)
        .build();
    label.add_css_class(class);
    label
}

fn preview_list(names: &gtk::StringList) -> gtk::ScrolledWindow {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(|_, item| {
        if let Some(item) = item.downcast_ref::<gtk::ListItem>() {
            item.set_child(Some(&gtk::Label::builder().xalign(0.0).build()));
        }
    });
    factory.connect_bind(|_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let name = item.item().and_downcast::<gtk::StringObject>();
        if let (Some(label), Some(name)) = (item.child().and_downcast::<gtk::Label>(), name) {
            label.set_label(&name.string());
        }
    });
    let selection = gtk::NoSelection::new(Some(names.clone()));
    let list = gtk::ListView::new(Some(selection), Some(factory));
    list.add_css_class("results");
    gtk::ScrolledWindow::builder()
        .child(&list)
        .min_content_height(96)
        .max_content_height(96)
        .build()
}

impl BulkCheckerView {
    pub fn new(selected: &[Platform]) -> Self {
        let choose = gtk::Button::with_label("Choose wordlist…");
        let lowercase = gtk::CheckButton::with_label("Convert to lowercase");
        let summary = label("Choose a .txt file with one username per line.", "muted");
        let preview = gtk::StringList::new(&[]);
        let picker = PlatformPicker::new(selected);
        let start = gtk::Button::with_label("Start");
        start.add_css_class("primary");
        let page = gtk::Box::new(gtk::Orientation::Vertical, 10);
        page.add_css_class("page");
        page.append(&label("Bulk check", "page-title"));
        page.append(&row(&[choose.upcast_ref(), lowercase.upcast_ref()]));
        page.append(&summary);
        page.append(&preview_list(&preview));
        page.append(&picker.root);
        page.append(&row(&[start.upcast_ref()]));
        let root = gtk::ScrolledWindow::builder().child(&page).build();

        Self {
            root,
            choose,
            lowercase,
            summary,
            preview,
            picker,
            start,
            page,
        }
    }
}
