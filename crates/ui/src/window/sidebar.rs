use gtk::prelude::*;

pub struct Page {
    pub id: &'static str,
    pub title: &'static str,
    icon: &'static str,
}

const fn page(id: &'static str, title: &'static str, icon: &'static str) -> Page {
    Page { id, title, icon }
}

pub const PAGES: [Page; 7] = [
    page("dashboard", "Dashboard", "view-grid-symbolic"),
    page("single", "Single Checker", "system-search-symbolic"),
    page("bulk", "Bulk Checker", "view-list-symbolic"),
    page("results", "Results", "object-select-symbolic"),
    page("history", "History", "document-open-recent-symbolic"),
    page("settings", "Settings", "emblem-system-symbolic"),
    page("about", "About", "dialog-information-symbolic"),
];

pub fn build(stack: &gtk::Stack, selected: &str) -> gtk::ListBox {
    let list = gtk::ListBox::new();
    list.add_css_class("sidebar");
    for page in &PAGES {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        row.append(&gtk::Image::from_icon_name(page.icon));
        row.append(&gtk::Label::new(Some(page.title)));
        list.append(&row);
    }
    list.connect_row_selected({
        let stack = stack.clone();
        move |_, row| {
            let index = row.and_then(|r| usize::try_from(r.index()).ok());
            if let Some(page) = index.and_then(|i| PAGES.get(i)) {
                stack.set_visible_child_name(page.id);
            }
        }
    });
    select(&list, selected);
    list
}

pub fn select(list: &gtk::ListBox, id: &str) {
    let index = PAGES.iter().position(|p| p.id == id).unwrap_or(0);
    let row = i32::try_from(index).ok().and_then(|i| list.row_at_index(i));
    list.select_row(row.as_ref());
}
