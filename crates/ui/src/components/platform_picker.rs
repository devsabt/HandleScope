use gtk::prelude::*;
use handlescout_domain::enums::Platform;

#[derive(Clone)]
pub struct PlatformPicker {
    pub root: gtk::FlowBox,
    pub platforms: Vec<(Platform, gtk::CheckButton)>,
}

impl PlatformPicker {
    pub fn new(selected: &[Platform]) -> Self {
        let root = gtk::FlowBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .max_children_per_line(6)
            .column_spacing(12)
            .build();
        let all = gtk::CheckButton::with_label("All");
        root.append(&all);
        let platforms: Vec<_> = Platform::ALL
            .into_iter()
            .map(|platform| {
                let button = gtk::CheckButton::with_label(&platform.to_string());
                button.set_active(selected.contains(&platform));
                root.append(&button);
                (platform, button)
            })
            .collect();
        link_all(&all, &platforms);
        Self { root, platforms }
    }

    pub fn selected(&self) -> Vec<Platform> {
        self.platforms
            .iter()
            .filter(|(_, button)| button.is_active())
            .map(|(platform, _)| *platform)
            .collect()
    }

    pub fn connect_changed(&self, changed: impl Fn() + Clone + 'static) {
        for (_, button) in &self.platforms {
            let changed = changed.clone();
            button.connect_toggled(move |_| changed());
        }
    }
}

/// "All" ticks every platform and follows them when they change.
fn link_all(all: &gtk::CheckButton, platforms: &[(Platform, gtk::CheckButton)]) {
    let buttons: Vec<_> = platforms.iter().map(|(_, b)| b.clone()).collect();
    all.set_active(buttons.iter().all(gtk::CheckButton::is_active));
    all.connect_toggled({
        let buttons = buttons.clone();
        move |all| {
            // Unticking "All" because one platform changed must not clear the rest.
            if all.is_active() {
                buttons.iter().for_each(|b| b.set_active(true));
            } else if buttons.iter().all(gtk::CheckButton::is_active) {
                buttons.iter().for_each(|b| b.set_active(false));
            }
        }
    });
    for button in &buttons {
        let (all, buttons) = (all.downgrade(), buttons.clone());
        button.connect_toggled(move |_| {
            if let Some(all) = all.upgrade() {
                all.set_active(buttons.iter().all(gtk::CheckButton::is_active));
            }
        });
    }
}
