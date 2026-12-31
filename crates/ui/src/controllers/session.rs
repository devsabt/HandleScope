//! Runs, shows, filters and exports one saved session.

use std::{
    cell::{Cell, RefCell},
    collections::HashSet,
    rc::Rc,
};

use gtk::{gio, glib, prelude::*};
use handlescout_application::{BulkControl, CheckerEvent};
use handlescout_domain::{entities::Progress, value_objects::SessionId};
use tokio::sync::mpsc;

use crate::{Services, components::SessionPanel, models::ResultFilter};

const PAGE: usize = 500;

/// Sessions running anywhere in this window.
pub type ActiveRuns = Rc<RefCell<HashSet<SessionId>>>;

pub struct SessionRun {
    pub panel: SessionPanel,
    services: Rc<Services>,
    status: gtk::Label,
    active: ActiveRuns,
    session: Cell<Option<SessionId>>,
    progress: Cell<Progress>,
    running: RefCell<Option<BulkControl>>,
    paused: Cell<bool>,
    /// Lets a newer load abandon an older one.
    generation: Cell<u64>,
    changed: RefCell<Option<Box<dyn Fn()>>>,
}

impl SessionRun {
    pub fn new(services: Rc<Services>, status: gtk::Label, active: ActiveRuns) -> Rc<Self> {
        let this = Rc::new(Self {
            panel: SessionPanel::new(),
            services,
            status,
            active,
            session: Cell::default(),
            progress: Cell::default(),
            running: RefCell::default(),
            paused: Cell::default(),
            generation: Cell::default(),
            changed: RefCell::default(),
        });
        this.connect();
        this.refresh();
        this
    }

    pub fn is_running(&self) -> bool {
        self.running.borrow().is_some()
    }

    /// Called whenever a run starts or stops.
    pub fn connect_changed(&self, changed: impl Fn() + 'static) {
        *self.changed.borrow_mut() = Some(Box::new(changed));
    }

    pub fn cancel(&self) {
        if let Some(control) = self.running.borrow().as_ref() {
            control.cancel();
        }
    }

    fn handler<W>(self: &Rc<Self>, action: fn(&Rc<Self>)) -> impl Fn(&W) + 'static {
        let weak = Rc::downgrade(self);
        move |_| {
            if let Some(this) = weak.upgrade() {
                action(&this);
            }
        }
    }

    fn connect(self: &Rc<Self>) {
        let panel = &self.panel;
        panel
            .pause
            .connect_clicked(self.handler(|t| t.toggle_pause()));
        panel.cancel.connect_clicked(self.handler(|t| t.cancel()));
        panel.resume.connect_clicked(self.handler(|t| t.run(false)));
        panel.retry.connect_clicked(self.handler(|t| t.run(true)));
        panel.export.connect_clicked(self.handler(|t| t.export()));
        panel
            .open
            .connect_clicked(self.handler(|t| t.open_selected()));
        panel
            .copy
            .connect_clicked(self.handler(|t| t.copy_selected()));
        panel
            .status_filter
            .connect_selected_notify(self.handler(|t| t.apply_filter()));
        panel
            .platform_filter
            .connect_selected_notify(self.handler(|t| t.apply_filter()));
    }

    fn window(&self) -> Option<gtk::Window> {
        self.panel.root.root().and_downcast()
    }

    fn refresh(&self) {
        let panel = &self.panel;
        let running = self.is_running();
        let progress = self.progress.get();
        let elsewhere = !running
            && self
                .session
                .get()
                .is_some_and(|id| self.active.borrow().contains(&id));
        let idle = !running && !elsewhere && self.session.get().is_some();
        panel.pause.set_sensitive(running);
        panel.pause.set_label(if self.paused.get() {
            "Unpause"
        } else {
            "Pause"
        });
        panel.cancel.set_sensitive(running);
        panel.resume.set_sensitive(idle && progress.remaining() > 0);
        panel.retry.set_sensitive(idle && progress.failed > 0);
        panel
            .export
            .set_sensitive(!running && progress.completed() > 0);
        if let Some(changed) = self.changed.borrow().as_ref() {
            changed();
        }
    }

    pub fn show_progress(&self, p: Progress) {
        self.progress.set(p);
        // Precision loss is irrelevant for a progress bar.
        let fraction = if p.total == 0 {
            0.0
        } else {
            p.completed() as f64 / p.total as f64
        };
        self.panel.bar.set_fraction(fraction);
        self.panel.counts.set_label(&format!(
            "Checks {} of {} · {} remaining · {} likely available · {} taken · \
             {} unknown · {} invalid · {} failed",
            p.completed(),
            p.total,
            p.remaining(),
            p.available,
            p.taken,
            p.unknown,
            p.invalid,
            p.failed
        ));
    }

    /// Empties the panel before a new session is created.
    pub fn reset(&self, total: usize) {
        self.generation.set(self.generation.get() + 1);
        self.session.set(None);
        self.panel.table.clear();
        self.show_progress(Progress::new(total));
        self.refresh();
    }

    /// Shows a saved session, reading its results a page at a time.
    pub fn load(self: &Rc<Self>, id: SessionId) {
        if self.is_running() {
            self.status
                .set_label("Finish or cancel the current run first");
            return;
        }
        self.reset(0);
        self.session.set(Some(id));
        let generation = self.generation.get();
        let this = Rc::clone(self);
        glib::spawn_future_local(async move {
            let mut offset = 0;
            loop {
                let repository = this.services.repository.clone();
                let page = this
                    .services
                    .runtime
                    .spawn(async move {
                        let progress = repository.progress(id).await?;
                        Ok::<_, handlescout_domain::errors::RepositoryError>((
                            progress,
                            repository.results(id, offset, PAGE).await?,
                        ))
                    })
                    .await;
                if this.generation.get() != generation {
                    return;
                }
                let Ok(Ok((progress, results))) = page else {
                    this.status.set_label("Could not load the saved results");
                    return;
                };
                let count = results.len();
                for result in results {
                    this.panel.table.push(result);
                }
                this.show_progress(progress);
                this.refresh();
                if count < PAGE {
                    return;
                }
                offset += count;
            }
        });
    }

    /// Re-reads the session in case another screen changed it.
    pub fn reload(self: &Rc<Self>) {
        if let (false, Some(id)) = (self.is_running(), self.session.get()) {
            self.load(id);
        }
    }

    /// Starts a session that has just been created.
    pub fn start(self: &Rc<Self>, id: SessionId) {
        self.session.set(Some(id));
        self.run(false);
    }

    /// Runs the pending checks of the current session.
    fn run(self: &Rc<Self>, retry_errors: bool) {
        let Some(id) = self.session.get() else {
            return;
        };
        // One session must never run twice at once.
        if self.running.borrow().is_some() || !self.active.borrow_mut().insert(id) {
            return;
        }
        if retry_errors {
            self.panel.table.remove_errors();
        }
        let control = BulkControl::default();
        *self.running.borrow_mut() = Some(control.clone());
        self.paused.set(false);
        self.status.set_label("Checking…");
        self.refresh();

        let (sender, mut events) = mpsc::channel(64);
        let engine = self.services.engine.borrow().clone();
        let repository = self.services.repository.clone();
        let limits = self.services.bulk_limits.borrow().clone();
        let task = self.services.runtime.spawn(async move {
            if retry_errors {
                repository.requeue_errors(id).await?;
            }
            let start = repository.progress(id).await?;
            // The first event shows where a resumed run begins.
            let _ = sender
                .send(CheckerEvent::ProgressUpdated {
                    session: id,
                    progress: start,
                })
                .await;
            engine
                .run_saved(repository, id, limits, sender, control)
                .await
        });

        let this = Rc::clone(self);
        glib::spawn_future_local(async move {
            let mut suspended = Vec::new();
            while let Some(event) = events.recv().await {
                match event {
                    CheckerEvent::CheckCompleted { result, .. } => this.panel.table.push(result),
                    CheckerEvent::ProgressUpdated { progress, .. } => {
                        this.show_progress(progress);
                    }
                    CheckerEvent::ProcessPaused { .. } => this.status.set_label("Paused"),
                    CheckerEvent::ProcessResumed { .. } => this.status.set_label("Checking…"),
                    CheckerEvent::PlatformSuspended {
                        platform, reason, ..
                    } => suspended.push(format!("{platform}: {reason}")),
                    _ => {}
                }
            }
            let message = match task.await {
                Ok(Ok(p)) if p.remaining() == 0 => "Run complete. Results are saved.".to_owned(),
                Ok(Ok(p)) if suspended.is_empty() => {
                    format!("Stopped with {} checks left. Press Resume.", p.remaining())
                }
                Ok(Ok(p)) => format!(
                    "{} checks left ({}). Resume later.",
                    p.remaining(),
                    suspended.join("; ")
                ),
                Ok(Err(error)) => format!("The run failed: {error}"),
                Err(error) => format!("The run stopped unexpectedly: {error}"),
            };
            this.finish(&message);
        });
    }

    fn finish(&self, message: &str) {
        self.running.borrow_mut().take();
        if let Some(id) = self.session.get() {
            self.active.borrow_mut().remove(&id);
        }
        self.paused.set(false);
        self.status.set_label(message);
        self.refresh();
    }

    fn toggle_pause(self: &Rc<Self>) {
        if let Some(control) = self.running.borrow().as_ref() {
            let pause = !self.paused.get();
            if pause {
                control.pause();
            } else {
                control.resume();
            }
            self.paused.set(pause);
        }
        self.refresh();
    }

    fn apply_filter(self: &Rc<Self>) {
        self.panel.table.set_filter(ResultFilter::from_positions(
            self.panel.status_filter.selected(),
            self.panel.platform_filter.selected(),
        ));
    }

    fn open_selected(self: &Rc<Self>) {
        let selected = self.panel.table.selected();
        if let Some(url) = selected.as_ref().and_then(|s| s.url()) {
            gtk::UriLauncher::new(url).launch(
                self.window().as_ref(),
                gio::Cancellable::NONE,
                |_| {},
            );
        }
    }

    fn copy_selected(self: &Rc<Self>) {
        if let Some(crate::models::RowState::Done(result)) = self.panel.table.selected() {
            let platform = result.context().platform;
            let text = crate::models::RowState::Done(result).summary(platform);
            self.panel.root.clipboard().set_text(&text);
            self.status.set_label("Result copied");
        }
    }

    fn export(self: &Rc<Self>) {
        let Some(id) = self.session.get() else {
            return;
        };
        let dialog = gtk::FileDialog::builder()
            .title("Export results (.csv or .json)")
            .initial_name("results.csv")
            .build();
        let this = Rc::clone(self);
        glib::spawn_future_local(async move {
            let Ok(file) = dialog.save_future(this.window().as_ref()).await else {
                return;
            };
            let Some(path) = file.path() else {
                return;
            };
            let exporter = this.services.exporter.clone();
            let task = this
                .services
                .runtime
                .spawn(async move { exporter.export(id, path).await });
            let message = match task.await {
                Ok(Ok(count)) => format!("Exported {count} results"),
                Ok(Err(error)) => format!("Export failed: {error}"),
                Err(error) => format!("Export failed: {error}"),
            };
            this.status.set_label(&message);
        });
    }
}
