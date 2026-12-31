mod header;
mod sidebar;

use std::rc::Rc;

use gtk::prelude::*;

use crate::{
    Services,
    controllers::{
        ActiveRuns, AppearanceSection, BulkCheck, Dashboard, History, SessionRun, Settings,
        SingleCheck,
    },
    theme_runtime::ThemeRuntime,
    views::{BulkCheckerView, SingleCheckerView, about},
};

pub fn build(
    app: &gtk::Application,
    services: Rc<Services>,
    theme: &Rc<ThemeRuntime>,
) -> gtk::ApplicationWindow {
    let stack = gtk::Stack::builder()
        .transition_type(gtk::StackTransitionType::Crossfade)
        .hexpand(true)
        .vexpand(true)
        .build();
    let status = gtk::Label::builder().label("Ready").xalign(0.0).build();
    status.add_css_class("statusbar");

    let active = ActiveRuns::default();
    let view = SingleCheckerView::new(&services.default_platforms);
    let single = SingleCheck::attach(view, Rc::clone(&services), status.clone(), active.clone());
    let bulk = BulkCheck::attach(
        BulkCheckerView::new(&services.default_platforms),
        Rc::clone(&services),
        status.clone(),
        SessionRun::new(Rc::clone(&services), status.clone(), active.clone()),
    );
    let results = SessionRun::new(Rc::clone(&services), status.clone(), active.clone());

    // The history screen needs the sidebar, which is built after the pages.
    let navigation: Rc<std::cell::OnceCell<gtk::ListBox>> = Rc::default();
    let settings = Settings::new(Rc::clone(&services), status.clone());
    let appearance = AppearanceSection::new(Rc::clone(&services), Rc::clone(theme), status.clone());
    settings.prepend_section(&appearance.root);
    let dashboard = Dashboard::new(Rc::clone(&services), active.clone(), {
        let navigation = Rc::clone(&navigation);
        move |page| {
            if let Some(list) = navigation.get() {
                sidebar::select(list, page);
            }
        }
    });
    let history = History::new(services, active, {
        let (results, navigation) = (Rc::clone(&results), Rc::clone(&navigation));
        move |id| {
            results.load(id);
            if let Some(list) = navigation.get() {
                sidebar::select(list, "results");
            }
        }
    });

    for page in sidebar::PAGES {
        match page.id {
            "single" => stack.add_named(single.widget(), Some(page.id)),
            "bulk" => stack.add_named(bulk.widget(), Some(page.id)),
            "results" => stack.add_named(&results_page(&results), Some(page.id)),
            "history" => stack.add_named(history.widget(), Some(page.id)),
            "dashboard" => stack.add_named(dashboard.widget(), Some(page.id)),
            "settings" => stack.add_named(settings.widget(), Some(page.id)),
            _ => stack.add_named(&about(), Some(page.id)),
        };
    }
    stack.connect_visible_child_name_notify({
        let (bulk, history) = (Rc::clone(&bulk), Rc::clone(&history));
        let (dashboard, settings) = (Rc::clone(&dashboard), Rc::clone(&settings));
        move |stack| match stack.visible_child_name().as_deref() {
            Some("bulk") => bulk.reload(),
            Some("history") => history.refresh(),
            Some("dashboard") => dashboard.refresh(),
            Some("settings") => settings.refresh(),
            _ => {}
        }
    });

    let body = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    let list = sidebar::build(&stack, "single");
    body.append(&list);
    // Set once, here, so this cannot already be filled.
    let _ = navigation.set(list);
    body.append(&stack);
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.append(&body);
    root.append(&status);

    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title("Handlescout")
        .default_width(1040)
        .default_height(700)
        .child(&root)
        .build();
    window.set_titlebar(Some(&header::build(&window)));
    window.set_size_request(760, 500);
    window.connect_close_request(move |_| {
        // Held here so its buttons keep working.
        let _ = &appearance;
        single.cancel();
        bulk.cancel();
        results.cancel();
        gtk::glib::Propagation::Proceed
    });
    window
}

fn results_page(run: &SessionRun) -> gtk::ScrolledWindow {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 12);
    page.add_css_class("page");
    let title = gtk::Label::builder().label("Results").xalign(0.0).build();
    title.add_css_class("page-title");
    let hint = gtk::Label::builder()
        .label("Open a run from History to see it here.")
        .xalign(0.0)
        .build();
    hint.add_css_class("muted");
    page.append(&title);
    page.append(&hint);
    page.append(&run.panel.root);
    gtk::ScrolledWindow::builder().child(&page).build()
}
