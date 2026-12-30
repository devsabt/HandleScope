use std::{cell::RefCell, rc::Rc};

use gtk::{gio, prelude::*};
use handlescout_domain::enums::Platform;

use crate::models::RowState;

pub struct ResultRow {
    pub platform: Platform,
    pub root: gtk::Box,
    state: Rc<RefCell<RowState>>,
    pill: gtk::Label,
    detail: gtk::Label,
    open: gtk::Button,
    copy: gtk::Button,
}

impl ResultRow {
    pub fn new(platform: Platform) -> Self {
        let root = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        root.add_css_class("result-row");
        let name = gtk::Label::builder()
            .label(platform.to_string())
            .xalign(0.0)
            .width_chars(10)
            .build();
        let pill = gtk::Label::builder().width_chars(15).build();
        pill.set_valign(gtk::Align::Center);
        let detail = gtk::Label::builder()
            .xalign(0.0)
            .hexpand(true)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .build();
        detail.add_css_class("muted");
        let open = gtk::Button::with_label("Open");
        let copy = gtk::Button::with_label("Copy");
        for child in [&name, &pill, &detail] {
            root.append(child);
        }
        root.append(&open);
        root.append(&copy);

        let state = Rc::new(RefCell::new(RowState::Idle));
        open.connect_clicked({
            let state = Rc::clone(&state);
            move |button| {
                if let Some(url) = state.borrow().url() {
                    let window = button.root().and_downcast::<gtk::Window>();
                    gtk::UriLauncher::new(url).launch(
                        window.as_ref(),
                        gio::Cancellable::NONE,
                        |_| {},
                    );
                }
            }
        });
        copy.connect_clicked({
            let state = Rc::clone(&state);
            move |button| {
                button
                    .clipboard()
                    .set_text(&state.borrow().summary(platform));
            }
        });
        let row = Self {
            platform,
            root,
            state,
            pill,
            detail,
            open,
            copy,
        };
        row.set(RowState::Idle);
        row
    }

    pub fn set(&self, state: RowState) {
        for class in RowState::CLASSES {
            self.pill.remove_css_class(class);
        }
        self.pill.add_css_class("pill");
        self.pill.add_css_class(state.css_class());
        self.pill.set_label(state.label());
        self.detail.set_label(&state.detail());
        self.detail.set_tooltip_text(Some(&state.detail()));
        self.open.set_sensitive(state.url().is_some());
        self.copy.set_sensitive(state.is_finished());
        *self.state.borrow_mut() = state;
    }

    pub fn state(&self) -> RowState {
        self.state.borrow().clone()
    }
}
