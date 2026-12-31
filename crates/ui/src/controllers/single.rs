//! Connects the single checker view to the engine.

use std::{cell::RefCell, rc::Rc, time::SystemTime};

use gtk::{glib, prelude::*};
use handlescout_application::{BulkControl, BulkLimits, CheckerEvent};
use handlescout_domain::{
    entities::{CheckJob, CheckSession, SessionKind},
    enums::Platform,
    value_objects::Username,
};
use tokio::sync::mpsc;

use super::ActiveRuns;
use crate::{Services, models::RowState, views::SingleCheckerView};

pub struct SingleCheck {
    view: SingleCheckerView,
    services: Rc<Services>,
    status: gtk::Label,
    active: ActiveRuns,
    running: RefCell<Option<BulkControl>>,
}

impl SingleCheck {
    pub fn attach(
        view: SingleCheckerView,
        services: Rc<Services>,
        status: gtk::Label,
        active: ActiveRuns,
    ) -> Rc<Self> {
        let this = Rc::new(Self {
            view,
            services,
            status,
            active,
            running: RefCell::default(),
        });
        this.connect();
        this.show_selected_rows();
        this
    }

    pub fn widget(&self) -> &gtk::ScrolledWindow {
        &self.view.root
    }

    pub fn cancel(&self) {
        if let Some(control) = self.running.borrow().as_ref() {
            control.cancel();
        }
    }

    /// Signal handlers hold weak references, so the widgets do not keep
    /// their own controller alive.
    fn handler<W>(self: &Rc<Self>, action: fn(&Rc<Self>)) -> impl Fn(&W) + 'static {
        let weak = Rc::downgrade(self);
        move |_| {
            if let Some(this) = weak.upgrade() {
                action(&this);
            }
        }
    }

    fn connect(self: &Rc<Self>) {
        let view = &self.view;
        view.entry.connect_changed(self.handler(|t| t.validate()));
        view.entry.connect_activate(self.handler(|t| t.check_all()));
        view.check.connect_clicked(self.handler(|t| t.check_all()));
        view.cancel.connect_clicked(self.handler(|t| t.cancel()));
        view.retry.connect_clicked(self.handler(|t| t.retry()));
        view.copy_all
            .connect_clicked(self.handler(|t| t.copy_results()));
        for (_, button) in &view.picker.platforms {
            button.connect_toggled(self.handler(|t| {
                t.validate();
                t.show_selected_rows();
            }));
        }
    }

    fn username(&self) -> Result<Username, String> {
        Username::parse(&self.view.entry.text()).map_err(|e| e.to_string())
    }

    fn validate(&self) {
        let parsed = self.username();
        let hint = match &parsed {
            Err(error) if !self.view.entry.text().is_empty() => error.as_str(),
            _ => "",
        };
        self.view.hint.set_label(hint);
        let idle = self.running.borrow().is_none();
        self.view
            .check
            .set_sensitive(idle && parsed.is_ok() && !self.view.picker.selected().is_empty());
    }

    fn show_selected_rows(&self) {
        let selected = self.view.picker.selected();
        for row in &self.view.rows {
            row.root.set_visible(selected.contains(&row.platform));
        }
    }

    fn check_all(self: &Rc<Self>) {
        let platforms = self.view.picker.selected();
        for row in &self.view.rows {
            row.set(RowState::Idle);
        }
        self.start(platforms);
    }

    fn retry(self: &Rc<Self>) {
        let platforms = self
            .view
            .rows
            .iter()
            .filter(|r| r.root.is_visible() && r.state().is_retryable())
            .map(|r| r.platform)
            .collect();
        self.start(platforms);
    }

    fn set_row(&self, platform: Platform, state: RowState) {
        if let Some(row) = self.view.rows.iter().find(|r| r.platform == platform) {
            row.set(state);
        }
    }

    fn set_busy(&self, busy: bool) {
        self.view.cancel.set_visible(busy);
        self.view.entry.set_sensitive(!busy);
        for (_, button) in &self.view.picker.platforms {
            button.set_sensitive(!busy);
        }
        self.validate();
        let rows = &self.view.rows;
        let visible = || rows.iter().filter(|r| r.root.is_visible());
        self.view
            .retry
            .set_sensitive(!busy && visible().any(|r| r.state().is_retryable()));
        self.view
            .copy_all
            .set_sensitive(!busy && visible().any(|r| r.state().is_finished()));
    }

    fn start(self: &Rc<Self>, platforms: Vec<Platform>) {
        let Ok(username) = self.username() else {
            return;
        };
        if platforms.is_empty() || self.running.borrow().is_some() {
            return;
        }
        for &platform in &platforms {
            self.set_row(platform, RowState::Waiting);
        }
        let jobs: Vec<CheckJob> = platforms
            .iter()
            .map(|&platform| CheckJob {
                username: username.clone(),
                platform,
            })
            .collect();

        let control = BulkControl::default();
        *self.running.borrow_mut() = Some(control.clone());
        self.status.set_label(&format!("Checking {username}…"));
        self.set_busy(true);

        let (sender, mut events) = mpsc::channel(32);
        let engine = self.services.engine.borrow().clone();
        let repository = self.services.repository.clone();
        let session = CheckSession::new(SessionKind::Single, SystemTime::now());
        let id = session.id();
        self.active.borrow_mut().insert(id);
        let task = self.services.runtime.spawn(async move {
            repository.create(&session, &jobs).await?;
            engine
                .run_saved(repository, session.id(), BulkLimits::new(), sender, control)
                .await
        });

        let this = Rc::clone(self);
        glib::spawn_future_local(async move {
            while let Some(event) = events.recv().await {
                this.apply(event);
            }
            let message = match task.await {
                Ok(Ok(p)) => format!("{} of {} platforms checked", p.completed(), p.total),
                Ok(Err(error)) => format!("The check failed: {error}"),
                Err(error) => format!("The check stopped unexpectedly: {error}"),
            };
            this.active.borrow_mut().remove(&id);
            this.finish(&message);
        });
    }

    fn apply(&self, event: CheckerEvent) {
        match event {
            CheckerEvent::CheckStarted { platform, .. } => {
                self.set_row(platform, RowState::Checking);
            }
            CheckerEvent::CheckCompleted { result, .. } => {
                let platform = result.context().platform;
                self.set_row(platform, RowState::Done(Box::new(result)));
            }
            CheckerEvent::PlatformSuspended {
                platform, reason, ..
            } => self.set_row(platform, RowState::Suspended(reason)),
            _ => {}
        }
    }

    fn finish(&self, message: &str) {
        self.running.borrow_mut().take();
        for row in &self.view.rows {
            if matches!(row.state(), RowState::Waiting | RowState::Checking) {
                row.set(RowState::Cancelled);
            }
        }
        self.status.set_label(message);
        self.set_busy(false);
    }

    fn copy_results(&self) {
        let text: Vec<String> = self
            .view
            .rows
            .iter()
            .filter(|r| r.root.is_visible() && r.state().is_finished())
            .map(|r| r.state().summary(r.platform))
            .collect();
        self.view.root.clipboard().set_text(&text.join("\n"));
        self.status.set_label("Results copied");
    }
}
