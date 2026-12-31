//! Totals, platform statistics, recent runs and shortcuts.

use std::rc::Rc;

use gtk::{glib, prelude::*};
use handlescout_domain::{
    entities::{CheckSession, Progress, Statistics},
    errors::RepositoryError,
};

use super::ActiveRuns;
use crate::{Services, models::session_summary};

const RECENT: usize = 5;

pub struct Dashboard {
    root: gtk::ScrolledWindow,
    content: gtk::Box,
    services: Rc<Services>,
    active: ActiveRuns,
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

fn card(title: &str, value: usize) -> gtk::Box {
    let card = gtk::Box::new(gtk::Orientation::Vertical, 4);
    card.add_css_class("card");
    card.set_hexpand(true);
    card.append(&label(&value.to_string(), "figure"));
    card.append(&label(title, "muted"));
    card
}

fn platform_table(statistics: &Statistics) -> gtk::Grid {
    let grid = gtk::Grid::builder()
        .row_spacing(8)
        .column_spacing(32)
        .build();
    grid.add_css_class("card");
    let headings = ["Platform", "Available", "Taken", "Inconclusive"];
    for (column, heading) in (0..).zip(headings) {
        grid.attach(&label(heading, "muted"), column, 0, 1, 1);
    }
    for (row, (platform, p)) in (1..).zip(&statistics.platforms) {
        let cells = [
            platform.to_string(),
            p.available.to_string(),
            p.taken.to_string(),
            (p.unknown + p.failed).to_string(),
        ];
        for (column, cell) in (0..).zip(cells) {
            grid.attach(&label(&cell, "cell"), column, row, 1, 1);
        }
    }
    grid
}

impl Dashboard {
    pub fn new(
        services: Rc<Services>,
        active: ActiveRuns,
        navigate: impl Fn(&str) + 'static,
    ) -> Rc<Self> {
        let navigate = Rc::new(navigate);
        let page = gtk::Box::new(gtk::Orientation::Vertical, 14);
        page.add_css_class("page");
        page.append(&label("Dashboard", "page-title"));
        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        for (title, target) in [("Check a username", "single"), ("Bulk check", "bulk")] {
            let button = gtk::Button::with_label(title);
            let navigate = Rc::clone(&navigate);
            button.connect_clicked(move |_| navigate(target));
            actions.append(&button);
        }
        page.append(&actions);
        let content = gtk::Box::new(gtk::Orientation::Vertical, 14);
        page.append(&content);
        let root = gtk::ScrolledWindow::builder().child(&page).build();
        Rc::new(Self {
            root,
            content,
            services,
            active,
        })
    }

    pub fn widget(&self) -> &gtk::ScrolledWindow {
        &self.root
    }

    pub fn refresh(self: &Rc<Self>) {
        let repository = self.services.repository.clone();
        let task = self.services.runtime.spawn(async move {
            let statistics = repository.statistics().await?;
            let mut recent = repository.sessions().await?;
            recent.truncate(RECENT);
            Ok::<_, RepositoryError>((statistics, recent))
        });
        let this = Rc::clone(self);
        glib::spawn_future_local(async move {
            let loaded = task.await;
            while let Some(child) = this.content.first_child() {
                this.content.remove(&child);
            }
            match loaded {
                Ok(Ok((statistics, recent))) => this.show(&statistics, &recent),
                _ => this
                    .content
                    .append(&label("Could not read the statistics.", "muted")),
            }
        });
    }

    fn show(&self, statistics: &Statistics, recent: &[(CheckSession, Progress)]) {
        let total =
            |pick: fn(&Progress) -> usize| statistics.platforms.iter().map(|(_, p)| pick(p)).sum();
        let cards = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        cards.append(&card("Usernames checked", statistics.usernames));
        cards.append(&card("Likely available", total(|p| p.available)));
        cards.append(&card("Taken", total(|p| p.taken)));
        cards.append(&card("Inconclusive", total(|p| p.unknown + p.failed)));
        self.content.append(&cards);
        self.content.append(&platform_table(statistics));
        self.content.append(&label("Recent runs", "entry-title"));
        if recent.is_empty() {
            self.content.append(&label("No runs yet.", "muted"));
        }
        for (session, progress) in recent {
            let summary = {
                let active = self.active.borrow().contains(&session.id());
                session_summary(session.kind(), session.state(), active, *progress)
            };
            self.content.append(&label(&summary, "muted"));
        }
    }
}
