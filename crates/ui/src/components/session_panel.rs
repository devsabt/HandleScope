//! Controls, progress, filters and results for one saved session.

use gtk::prelude::*;
use handlescout_domain::enums::Platform;

use crate::{components::ResultTable, models::ResultFilter};

pub struct SessionPanel {
    pub root: gtk::Box,
    pub pause: gtk::Button,
    pub cancel: gtk::Button,
    pub resume: gtk::Button,
    pub retry: gtk::Button,
    pub export: gtk::Button,
    pub bar: gtk::ProgressBar,
    pub counts: gtk::Label,
    pub status_filter: gtk::DropDown,
    pub platform_filter: gtk::DropDown,
    pub open: gtk::Button,
    pub copy: gtk::Button,
    pub table: ResultTable,
}

fn row(children: &[&gtk::Button]) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    children.iter().for_each(|child| row.append(*child));
    row
}

impl SessionPanel {
    pub fn new() -> Self {
        let pause = gtk::Button::with_label("Pause");
        let cancel = gtk::Button::with_label("Cancel");
        let resume = gtk::Button::with_label("Resume");
        let retry = gtk::Button::with_label("Retry failed");
        let export = gtk::Button::with_label("Export…");
        let bar = gtk::ProgressBar::new();
        let counts = gtk::Label::builder()
            .label("No run yet")
            .xalign(0.0)
            .wrap(true)
            .build();
        counts.add_css_class("muted");
        let status_filter = gtk::DropDown::from_strings(&ResultFilter::STATUS_NAMES);
        let names: Vec<String> = std::iter::once("All platforms".to_owned())
            .chain(Platform::ALL.map(|p| p.to_string()))
            .collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let platform_filter = gtk::DropDown::from_strings(&names);
        let open = gtk::Button::with_label("Open selected");
        let copy = gtk::Button::with_label("Copy selected");
        let table = ResultTable::new();

        let filters = row(&[&open, &copy]);
        filters.prepend(&platform_filter);
        filters.prepend(&status_filter);

        let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
        root.set_vexpand(true);
        root.append(&row(&[&pause, &cancel, &resume, &retry, &export]));
        root.append(&bar);
        root.append(&counts);
        root.append(&filters);
        root.append(&table.root);

        Self {
            root,
            pause,
            cancel,
            resume,
            retry,
            export,
            bar,
            counts,
            status_filter,
            platform_filter,
            open,
            copy,
            table,
        }
    }
}
