//! Widgets only. Behaviour lives in the controller.

use gtk::prelude::*;
use handlescout_domain::enums::Platform;

use crate::components::{PlatformPicker, ResultRow};

pub struct SingleCheckerView {
    pub root: gtk::ScrolledWindow,
    pub entry: gtk::Entry,
    pub hint: gtk::Label,
    pub picker: PlatformPicker,
    pub check: gtk::Button,
    pub cancel: gtk::Button,
    pub retry: gtk::Button,
    pub copy_all: gtk::Button,
    pub rows: Vec<ResultRow>,
}

impl SingleCheckerView {
    pub fn new(selected: &[Platform]) -> Self {
        let page = gtk::Box::new(gtk::Orientation::Vertical, 12);
        page.add_css_class("page");

        let title = gtk::Label::builder()
            .label("Check a username")
            .xalign(0.0)
            .build();
        title.add_css_class("page-title");
        let entry = gtk::Entry::builder()
            .placeholder_text("Username, for example devsabt")
            .hexpand(true)
            .max_length(101)
            .build();
        let check = gtk::Button::with_label("Check");
        check.add_css_class("primary");
        check.set_sensitive(false);
        let cancel = gtk::Button::with_label("Cancel");
        cancel.set_visible(false);
        let input = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        input.append(&entry);
        input.append(&cancel);
        input.append(&check);
        let hint = gtk::Label::builder().xalign(0.0).build();
        hint.add_css_class("hint");

        let picker = PlatformPicker::new(selected);

        let retry = gtk::Button::with_label("Retry failed");
        retry.set_sensitive(false);
        let copy_all = gtk::Button::with_label("Copy results");
        copy_all.set_sensitive(false);
        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        actions.set_halign(gtk::Align::End);
        actions.append(&retry);
        actions.append(&copy_all);

        let list = gtk::Box::new(gtk::Orientation::Vertical, 0);
        list.add_css_class("results");
        let rows: Vec<_> = Platform::ALL.into_iter().map(ResultRow::new).collect();
        for row in &rows {
            list.append(&row.root);
        }

        for child in [
            title.upcast_ref::<gtk::Widget>(),
            input.upcast_ref(),
            hint.upcast_ref(),
            picker.root.upcast_ref(),
            list.upcast_ref(),
            actions.upcast_ref(),
        ] {
            page.append(child);
        }
        let root = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&page)
            .build();
        Self {
            root,
            entry,
            hint,
            picker,
            check,
            cancel,
            retry,
            copy_all,
            rows,
        }
    }
}
