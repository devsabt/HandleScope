//! Imports a wordlist and starts a session from it.

use std::{cell::RefCell, path::PathBuf, rc::Rc, time::SystemTime};

use gtk::{gio, glib, prelude::*};
use handlescout_application::wordlist::{self, ImportRules, Wordlist};
use handlescout_domain::{
    entities::{CheckJob, CheckSession, SessionKind},
    value_objects::Username,
};

use super::SessionRun;
use crate::{Services, views::BulkCheckerView};

const MAX_BYTES: u64 = 5 * 1024 * 1024;

fn read(path: PathBuf, lowercase: bool) -> Result<Wordlist, String> {
    let size = std::fs::metadata(&path).map_err(|e| e.to_string())?.len();
    if size > MAX_BYTES {
        return Err("the file is larger than 5 MB".into());
    }
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let rules = ImportRules {
        lowercase,
        ..ImportRules::default()
    };
    Ok(wordlist::parse(&text, rules))
}

fn text_filter(name: &str, pattern: &str) -> gio::ListStore {
    let filter = gtk::FileFilter::new();
    filter.set_name(Some(name));
    filter.add_pattern(pattern);
    let filters = gio::ListStore::new::<gtk::FileFilter>();
    filters.append(&filter);
    filters
}

pub struct BulkCheck {
    view: BulkCheckerView,
    services: Rc<Services>,
    status: gtk::Label,
    run: Rc<SessionRun>,
    names: RefCell<Vec<Username>>,
    saving: std::cell::Cell<bool>,
}

impl BulkCheck {
    pub fn attach(
        view: BulkCheckerView,
        services: Rc<Services>,
        status: gtk::Label,
        run: Rc<SessionRun>,
    ) -> Rc<Self> {
        view.page.append(&run.panel.root);
        let this = Rc::new(Self {
            view,
            services,
            status,
            run,
            names: RefCell::default(),
            saving: std::cell::Cell::default(),
        });
        this.connect();
        this.refresh();
        this
    }

    pub fn widget(&self) -> &gtk::ScrolledWindow {
        &self.view.root
    }

    pub fn cancel(&self) {
        self.run.cancel();
    }

    pub fn reload(&self) {
        self.run.reload();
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
        let view = &self.view;
        view.choose.connect_clicked(self.handler(|t| t.choose()));
        view.start.connect_clicked(self.handler(|t| t.start()));
        let weak = Rc::downgrade(self);
        view.picker.connect_changed(move || {
            if let Some(this) = weak.upgrade() {
                this.refresh();
            }
        });
        let weak = Rc::downgrade(self);
        self.run.connect_changed(move || {
            if let Some(this) = weak.upgrade() {
                this.refresh();
            }
        });
    }

    fn window(&self) -> Option<gtk::Window> {
        self.view.root.root().and_downcast()
    }

    fn refresh(&self) {
        let view = &self.view;
        let busy = self.saving.get() || self.run.is_running();
        let ready = !self.names.borrow().is_empty() && !view.picker.selected().is_empty();
        view.start.set_sensitive(!busy && ready);
        view.choose.set_sensitive(!busy);
        view.lowercase.set_sensitive(!busy);
        view.picker.root.set_sensitive(!busy);
    }

    fn choose(self: &Rc<Self>) {
        let dialog = gtk::FileDialog::builder()
            .title("Choose a wordlist")
            .filters(&text_filter("Text files", "*.txt"))
            .build();
        let this = Rc::clone(self);
        glib::spawn_future_local(async move {
            // An error here means the dialog was dismissed.
            let Ok(file) = dialog.open_future(this.window().as_ref()).await else {
                return;
            };
            let Some(path) = file.path() else {
                return;
            };
            let lowercase = this.view.lowercase.is_active();
            let loaded = this
                .services
                .runtime
                .spawn_blocking(move || read(path, lowercase))
                .await;
            match loaded {
                Ok(Ok(list)) => this.show_list(list),
                Ok(Err(error)) => this
                    .view
                    .summary
                    .set_label(&format!("Could not import: {error}")),
                Err(error) => this
                    .view
                    .summary
                    .set_label(&format!("Could not import: {error}")),
            }
        });
    }

    fn show_list(&self, list: Wordlist) {
        let mut summary = format!(
            "Usernames: {} · Duplicates removed: {} · Lines rejected: {}",
            list.usernames.len(),
            list.duplicates,
            list.rejected.len()
        );
        if let Some((line, reason)) = list.rejected.first() {
            summary.push_str(&format!(" (first: line {line}, {reason})"));
        }
        if list.truncated > 0 {
            summary.push_str(&format!(" · {} over the limit", list.truncated));
        }
        if let Some(cap) = self.services.bulk_limits.borrow().values().next() {
            summary.push_str(&format!(
                "\nX is billed per lookup; each run stops after {cap}."
            ));
        }
        self.view.summary.set_label(&summary);
        let names: Vec<&str> = list.usernames.iter().map(Username::as_str).collect();
        self.view
            .preview
            .splice(0, self.view.preview.n_items(), &names);
        *self.names.borrow_mut() = list.usernames;
        self.refresh();
    }

    fn start(self: &Rc<Self>) {
        let platforms = self.view.picker.selected();
        let jobs: Vec<CheckJob> = self
            .names
            .borrow()
            .iter()
            .flat_map(|username| {
                platforms.iter().map(|&platform| CheckJob {
                    username: username.clone(),
                    platform,
                })
            })
            .collect();
        if jobs.is_empty() || self.saving.get() || self.run.is_running() {
            return;
        }
        self.run.reset(jobs.len());
        self.saving.set(true);
        self.status.set_label("Saving the session…");
        self.refresh();

        let session = CheckSession::new(SessionKind::Bulk, SystemTime::now());
        let id = session.id();
        let repository = self.services.repository.clone();
        let task = self
            .services
            .runtime
            .spawn(async move { repository.create(&session, &jobs).await });
        let this = Rc::clone(self);
        glib::spawn_future_local(async move {
            let saved = task.await;
            this.saving.set(false);
            match saved {
                Ok(Ok(())) => this.run.start(id),
                Ok(Err(error)) => this.status.set_label(&format!("Could not save: {error}")),
                Err(error) => this.status.set_label(&format!("Could not save: {error}")),
            }
            this.refresh();
        });
    }
}
