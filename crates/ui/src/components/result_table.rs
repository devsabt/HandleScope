//! A virtualized, filterable table: only visible rows have widgets.

use std::{cell::Cell, rc::Rc};

use gtk::{gio, glib, pango, prelude::*};
use handlescout_domain::entities::AvailabilityResult;

use crate::models::{ResultFilter, RowState};

pub struct ResultTable {
    pub root: gtk::ScrolledWindow,
    store: gio::ListStore,
    selection: gtk::SingleSelection,
    filter: gtk::CustomFilter,
    criteria: Rc<Cell<ResultFilter>>,
}

fn state(object: &glib::Object) -> Option<RowState> {
    let boxed = object.downcast_ref::<glib::BoxedAnyObject>()?;
    let result = boxed.try_borrow::<AvailabilityResult>().ok()?;
    Some(RowState::Done(Box::new(result.clone())))
}

fn column(
    title: &str,
    expand: bool,
    text: fn(&AvailabilityResult, &RowState) -> String,
) -> gtk::ColumnViewColumn {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(|_, item| {
        if let Some(item) = item.downcast_ref::<gtk::ListItem>() {
            let label = gtk::Label::builder()
                .xalign(0.0)
                .ellipsize(pango::EllipsizeMode::End)
                .build();
            item.set_child(Some(&label));
        }
    });
    factory.connect_bind(move |_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let label = item.child().and_downcast::<gtk::Label>();
        let object = item.item();
        let (Some(label), Some(object)) = (label, object) else {
            return;
        };
        if let Some(RowState::Done(result)) = state(&object) {
            let row = RowState::Done(result.clone());
            label.set_label(&text(&result, &row));
            // Cells are recycled, so the previous colour must go.
            for class in RowState::CLASSES {
                label.remove_css_class(class);
            }
            if label.label() == row.label() {
                label.add_css_class(row.css_class());
            }
        }
    });
    let column = gtk::ColumnViewColumn::new(Some(title), Some(factory));
    column.set_expand(expand);
    column.set_resizable(true);
    column
}

impl ResultTable {
    pub fn new() -> Self {
        let store = gio::ListStore::new::<glib::BoxedAnyObject>();
        let criteria = Rc::new(Cell::new(ResultFilter::default()));
        let filter = gtk::CustomFilter::new({
            let criteria = Rc::clone(&criteria);
            move |object| {
                object
                    .downcast_ref::<glib::BoxedAnyObject>()
                    .and_then(|b| b.try_borrow::<AvailabilityResult>().ok())
                    .is_some_and(|r| criteria.get().matches(&r))
            }
        });
        let model = gtk::FilterListModel::new(Some(store.clone()), Some(filter.clone()));
        let selection = gtk::SingleSelection::new(Some(model));
        let view = gtk::ColumnView::new(Some(selection.clone()));
        view.add_css_class("results");
        view.append_column(&column("Username", true, |r, _| {
            r.context().username.to_string()
        }));
        view.append_column(&column("Platform", false, |r, _| {
            r.context().platform.to_string()
        }));
        view.append_column(&column("Status", false, |_, row| row.label().to_owned()));
        view.append_column(&column("Details", true, |_, row| row.detail()));
        view.connect_activate(|view, position| {
            let object = view.model().and_then(|m| m.item(position));
            if let Some(url) = object
                .and_then(|o| state(&o))
                .and_then(|s| s.url().map(str::to_owned))
            {
                let window = view.root().and_downcast::<gtk::Window>();
                gtk::UriLauncher::new(&url).launch(window.as_ref(), gio::Cancellable::NONE, |_| {});
            }
        });
        let root = gtk::ScrolledWindow::builder()
            .child(&view)
            .vexpand(true)
            .min_content_height(200)
            .build();
        Self {
            root,
            store,
            selection,
            filter,
            criteria,
        }
    }

    pub fn push(&self, result: AvailabilityResult) {
        self.store.append(&glib::BoxedAnyObject::new(result));
    }

    pub fn clear(&self) {
        self.store.remove_all();
    }

    /// Drops failed rows before their checks run again.
    pub fn remove_errors(&self) {
        use handlescout_domain::enums::AvailabilityStatus;
        self.store.retain(|object| {
            object
                .downcast_ref::<glib::BoxedAnyObject>()
                .and_then(|b| b.try_borrow::<AvailabilityResult>().ok())
                .is_some_and(|r| r.status() != AvailabilityStatus::Error)
        });
    }

    pub fn set_filter(&self, criteria: ResultFilter) {
        self.criteria.set(criteria);
        self.filter.changed(gtk::FilterChange::Different);
    }

    pub fn selected(&self) -> Option<RowState> {
        self.selection.selected_item().and_then(|o| state(&o))
    }
}
