//! Edits preferences and credentials. Stored secrets are never shown.

use std::rc::Rc;

use gtk::{glib, prelude::*};
use handlescout_application::{Applied, Credential, CredentialSource, Preferences};

use crate::{Services, components::PlatformPicker};

struct Field {
    credential: Credential,
    entry: gtk::PasswordEntry,
    source: gtk::Label,
}

pub struct Settings {
    root: gtk::ScrolledWindow,
    page: gtk::Box,
    services: Rc<Services>,
    status: gtk::Label,
    picker: PlatformPicker,
    concurrency: gtk::SpinButton,
    timeout: gtk::SpinButton,
    delay: gtk::SpinButton,
    retries: gtk::SpinButton,
    x_cap: gtk::SpinButton,
    fields: Vec<Field>,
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

fn title(credential: Credential) -> &'static str {
    match credential {
        Credential::GitHubToken => "GitHub token",
        Credential::XToken => "X bearer token",
        Credential::YouTubeKey => "YouTube API key",
        Credential::InstagramToken => "Instagram token",
        Credential::InstagramAccountId => "Instagram account ID",
    }
}

fn source_text(source: CredentialSource) -> &'static str {
    match source {
        CredentialSource::NotSet => "Not set",
        CredentialSource::Environment => "Set by environment",
        CredentialSource::Keychain => "In keychain",
        CredentialSource::SessionOnly => "Until you quit",
    }
}

/// Ranges match what the configuration file accepts.
fn number(grid: &gtk::Grid, row: i32, title: &str, min: f64, max: f64) -> gtk::SpinButton {
    let spin = gtk::SpinButton::with_range(min, max, 1.0);
    grid.attach(&label(title, "cell"), 0, row, 1, 1);
    grid.attach(&spin, 1, row, 1, 1);
    spin
}

fn grid() -> gtk::Grid {
    let grid = gtk::Grid::builder()
        .row_spacing(8)
        .column_spacing(12)
        .build();
    grid.add_css_class("card");
    grid
}

impl Settings {
    pub fn new(services: Rc<Services>, status: gtk::Label) -> Rc<Self> {
        let picker = PlatformPicker::new(&services.default_platforms);
        let network = grid();
        let concurrency = number(&network, 0, "Concurrent requests", 1.0, 16.0);
        let delay = number(&network, 1, "Delay per platform (ms)", 200.0, 60_000.0);
        let timeout = number(&network, 2, "Request timeout (seconds)", 1.0, 120.0);
        let retries = number(&network, 3, "Retries", 0.0, 10.0);
        let x_cap = number(&network, 4, "X lookups per bulk run", 0.0, 100_000.0);
        let save = gtk::Button::with_label("Save settings");
        save.add_css_class("primary");
        save.set_halign(gtk::Align::Start);

        let secrets = grid();
        let mut fields = Vec::new();
        let mut buttons = Vec::new();
        for (row, credential) in (0..).zip(Credential::ALL) {
            let entry = gtk::PasswordEntry::builder()
                .show_peek_icon(true)
                .hexpand(true)
                .placeholder_text("Enter a new value")
                .build();
            let source = label("", "muted");
            let store = gtk::Button::with_label("Store");
            let remove = gtk::Button::with_label("Remove");
            secrets.attach(&label(title(credential), "cell"), 0, row, 1, 1);
            secrets.attach(&entry, 1, row, 1, 1);
            secrets.attach(&source, 2, row, 1, 1);
            secrets.attach(&store, 3, row, 1, 1);
            secrets.attach(&remove, 4, row, 1, 1);
            buttons.push((store, remove));
            fields.push(Field {
                credential,
                entry,
                source,
            });
        }

        let page = gtk::Box::new(gtk::Orientation::Vertical, 12);
        page.add_css_class("page");
        page.append(&label("Settings", "page-title"));
        page.append(&label(
            "Default platforms (applied at next start)",
            "entry-title",
        ));
        page.append(&picker.root);
        page.append(&label("Network", "entry-title"));
        page.append(&network);
        page.append(&save);
        page.append(&label("API credentials", "entry-title"));
        page.append(&secrets);
        let root = gtk::ScrolledWindow::builder().child(&page).build();
        let page_handle = page.clone();

        let this = Rc::new(Self {
            root,
            page: page_handle,
            services,
            status,
            picker,
            concurrency,
            timeout,
            delay,
            retries,
            x_cap,
            fields,
        });
        let weak = Rc::downgrade(&this);
        save.connect_clicked(move |_| {
            if let Some(this) = weak.upgrade() {
                this.save();
            }
        });
        for (index, (store, remove)) in buttons.into_iter().enumerate() {
            for (button, keep) in [(store, true), (remove, false)] {
                let weak = Rc::downgrade(&this);
                button.connect_clicked(move |_| {
                    if let Some(this) = weak.upgrade() {
                        this.change_credential(index, keep);
                    }
                });
            }
        }
        this
    }

    pub fn widget(&self) -> &gtk::ScrolledWindow {
        &self.root
    }

    /// Adds a section directly under the page title.
    pub fn prepend_section(&self, section: &gtk::Box) {
        self.page
            .insert_child_after(section, self.page.first_child().as_ref());
    }

    pub fn refresh(self: &Rc<Self>) {
        let service = self.services.settings.clone();
        let task = self.services.runtime.spawn(async move {
            (
                service.preferences().await,
                service.credential_sources().await,
            )
        });
        let this = Rc::clone(self);
        glib::spawn_future_local(async move {
            let Ok((preferences, sources)) = task.await else {
                return;
            };
            this.show(&preferences);
            for (credential, source) in sources.unwrap_or_default() {
                if let Some(field) = this.fields.iter().find(|f| f.credential == credential) {
                    field.source.set_label(source_text(source));
                }
            }
        });
    }

    fn show(&self, p: &Preferences) {
        for (platform, button) in &self.picker.platforms {
            button.set_active(p.default_platforms.contains(platform));
        }
        // Every value is small enough to be exact as a float.
        self.concurrency.set_value(p.max_concurrency as f64);
        self.timeout.set_value(p.request_timeout_secs as f64);
        self.delay.set_value(p.request_delay_ms as f64);
        self.retries.set_value(f64::from(p.max_retries));
        self.x_cap.set_value(p.max_x_lookups_per_run as f64);
    }

    fn read(&self) -> Preferences {
        // The spin buttons cannot go below zero.
        let value = |spin: &gtk::SpinButton| u32::try_from(spin.value_as_int()).unwrap_or(0);
        Preferences {
            default_platforms: self.picker.selected(),
            max_concurrency: value(&self.concurrency) as usize,
            request_timeout_secs: value(&self.timeout).into(),
            request_delay_ms: value(&self.delay).into(),
            max_retries: value(&self.retries),
            max_x_lookups_per_run: value(&self.x_cap) as usize,
        }
    }

    fn save(self: &Rc<Self>) {
        let preferences = self.read();
        let service = self.services.settings.clone();
        let task = self
            .services
            .runtime
            .spawn(async move { service.save(preferences).await });
        self.finish(task, "Settings saved");
    }

    fn change_credential(self: &Rc<Self>, index: usize, keep: bool) {
        let Some(field) = self.fields.get(index) else {
            return;
        };
        let text = field.entry.text().trim().to_owned();
        if keep && text.is_empty() {
            self.status.set_label("Enter a value first");
            return;
        }
        field.entry.set_text("");
        let credential = field.credential;
        let service = self.services.settings.clone();
        let task = self.services.runtime.spawn(async move {
            service
                .set_credential(credential, keep.then_some(text))
                .await
        });
        self.finish(task, "Credentials updated");
    }

    /// Puts the new engine into use for runs started from now on.
    fn finish(
        self: &Rc<Self>,
        task: tokio::task::JoinHandle<Result<Applied, String>>,
        done: &'static str,
    ) {
        let this = Rc::clone(self);
        glib::spawn_future_local(async move {
            match task.await {
                Ok(Ok(applied)) => {
                    *this.services.engine.borrow_mut() = applied.engine;
                    *this.services.bulk_limits.borrow_mut() = applied.bulk_limits;
                    this.status.set_label(done);
                    this.refresh();
                }
                Ok(Err(error)) => this.status.set_label(&format!("Not saved: {error}")),
                Err(error) => this.status.set_label(&format!("Not saved: {error}")),
            }
        });
    }
}
