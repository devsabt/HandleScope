//! Lists saved sessions and opens one.

use std::{rc::Rc, time::UNIX_EPOCH};

use gtk::{glib, prelude::*};
use handlescout_domain::{errors::RepositoryError, value_objects::SessionId};

use super::ActiveRuns;
use crate::{Services, models::session_summary};

const SHOWN: usize = 200;

pub struct History {
    root: gtk::ScrolledWindow,
    list: gtk::Box,
    services: Rc<Services>,
    active: ActiveRuns,
    open: Rc<dyn Fn(SessionId)>,
}

fn date(time: std::time::SystemTime) -> String {
    time.duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_secs()).ok())
        .and_then(|s| glib::DateTime::from_unix_local(s).ok())
        .and_then(|d| d.format("%e %b %Y, %H:%M").ok())
        .map_or_else(String::new, |s| s.trim().to_owned())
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

impl History {
    pub fn new(
        services: Rc<Services>,
        active: ActiveRuns,
        open: impl Fn(SessionId) + 'static,
    ) -> Rc<Self> {
        let page = gtk::Box::new(gtk::Orientation::Vertical, 12);
        page.add_css_class("page");
        page.append(&label("History", "page-title"));
        let list = gtk::Box::new(gtk::Orientation::Vertical, 0);
        list.add_css_class("results");
        page.append(&list);
        let root = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&page)
            .build();
        Rc::new(Self {
            root,
            list,
            services,
            active,
            open: Rc::new(open),
        })
    }

    pub fn widget(&self) -> &gtk::ScrolledWindow {
        &self.root
    }

    pub fn refresh(self: &Rc<Self>) {
        let repository = self.services.repository.clone();
        let task = self.services.runtime.spawn(async move {
            let mut rows = Vec::new();
            for (session, progress) in repository.sessions().await?.into_iter().take(SHOWN) {
                let first = repository.results(session.id(), 0, 1).await?;
                let name = first.first().map(|r| r.context().username.to_string());
                rows.push((session, progress, name));
            }
            Ok::<_, RepositoryError>(rows)
        });
        let this = Rc::clone(self);
        glib::spawn_future_local(async move {
            let loaded = task.await;
            while let Some(child) = this.list.first_child() {
                this.list.remove(&child);
            }
            let Ok(Ok(rows)) = loaded else {
                this.message("Could not read the history.");
                return;
            };
            if rows.is_empty() {
                this.message("Nothing yet. Your checks will appear here.");
            }
            for (session, progress, name) in rows {
                let id = session.id();
                let active = this.active.borrow().contains(&id);
                let title = format!(
                    "{} · starts with {}",
                    date(session.created_at()),
                    name.as_deref().unwrap_or("(no results yet)")
                );
                let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
                text.set_hexpand(true);
                text.append(&label(&title, "entry-title"));
                text.append(&label(
                    &session_summary(session.kind(), session.state(), active, progress),
                    "muted",
                ));
                let button = gtk::Button::with_label("Open");
                button.set_valign(gtk::Align::Center);
                let open = Rc::clone(&this.open);
                button.connect_clicked(move |_| open(id));
                let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
                row.add_css_class("result-row");
                row.append(&text);
                row.append(&button);
                this.list.append(&row);
            }
        });
    }

    fn message(&self, text: &str) {
        let message = label(text, "muted");
        message.add_css_class("result-row");
        self.list.append(&message);
    }
}
