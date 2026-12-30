mod header;
mod sidebar;

use std::rc::Rc;

use gtk::prelude::*;

use crate::{
    Services,
    controllers::{ActiveRuns, BulkCheck, History, SessionRun, SingleCheck},
    views::{BulkCheckerView, SingleCheckerView, about, placeholder},
};

pub fn build(app: &gtk::Application, services: Rc<Services>) -> gtk::ApplicationWindow {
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
            "about" => stack.add_named(&about(), Some(page.id)),
            _ => stack.add_named(&placeholder(page.title), Some(page.id)),
        };
    }
    stack.connect_visible_child_name_notify({
        let (bulk, history) = (Rc::clone(&bulk), Rc::clone(&history));
        move |stack| match stack.visible_child_name().as_deref() {
            Some("bulk") => bulk.reload(),
            Some("history") => history.refresh(),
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
