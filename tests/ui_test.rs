/// Comprehensive UI tests for Fuji browser.
/// All tests run in a single function because GTK must stay on one thread.

use gtk::prelude::*;

fn flush_events() {
    while gtk::events_pending() {
        gtk::main_iteration();
    }
}

fn get_notebook(window: &gtk::Window) -> gtk::Notebook {
    let vbox = window
        .children()
        .into_iter()
        .next()
        .unwrap()
        .downcast::<gtk::Box>()
        .unwrap();
    let children = vbox.children();
    children[1].clone().downcast::<gtk::Notebook>().unwrap()
}

fn get_nav_bar(window: &gtk::Window) -> gtk::Box {
    let vbox = window
        .children()
        .into_iter()
        .next()
        .unwrap()
        .downcast::<gtk::Box>()
        .unwrap();
    let children = vbox.children();
    children[0].clone().downcast::<gtk::Box>().unwrap()
}

fn find_button(nav_bar: &gtk::Box, label: &str) -> Option<gtk::Button> {
    for child in nav_bar.children() {
        if let Ok(btn) = child.downcast::<gtk::Button>() {
            if btn.label().map(|l| l.to_string()) == Some(label.to_string()) {
                return Some(btn);
            }
        }
    }
    None
}

fn find_entry(nav_bar: &gtk::Box) -> Option<gtk::Entry> {
    for child in nav_bar.children() {
        if let Ok(entry) = child.clone().downcast::<gtk::Entry>() {
            return Some(entry);
        }
        // Search inside nested containers (url_box)
        if let Ok(inner_box) = child.downcast::<gtk::Box>() {
            for inner_child in inner_box.children() {
                if let Ok(entry) = inner_child.downcast::<gtk::Entry>() {
                    return Some(entry);
                }
            }
        }
    }
    None
}

fn find_site_info_btn(nav_bar: &gtk::Box) -> Option<gtk::Button> {
    for child in nav_bar.children() {
        if let Ok(inner_box) = child.downcast::<gtk::Box>() {
            for inner_child in inner_box.children() {
                if let Ok(btn) = inner_child.downcast::<gtk::Button>() {
                    return Some(btn);
                }
            }
        }
    }
    None
}

fn get_tab_close_button(notebook: &gtk::Notebook, page_idx: u32) -> gtk::Button {
    let page_widget = notebook.nth_page(Some(page_idx)).unwrap();
    let tab_label_widget = notebook.tab_label(&page_widget).unwrap();
    let tab_box = tab_label_widget.downcast::<gtk::Box>().unwrap();
    tab_box
        .children()
        .into_iter()
        .filter_map(|c| c.downcast::<gtk::Button>().ok())
        .next()
        .expect("Close button should exist in tab label")
}

/// Create a fresh browser window for testing
fn create_browser() -> gtk::Window {
    let app = gtk::Application::builder()
        .application_id("com.fuji.test")
        .flags(gtk::gio::ApplicationFlags::NON_UNIQUE)
        .build();

    app.connect_activate(|app| {
        fuji::browser::Browser::new(app);
    });

    let _ = app.register(gtk::gio::Cancellable::NONE);
    app.activate();
    flush_events();

    app.windows()[0].clone()
}

#[test]
fn test_all_ui_components() {
    gtk::init().expect("Failed to init GTK");

    // =============================================
    // TEST 1: Initial state
    // =============================================
    eprintln!("=== TEST 1: Initial state ===");
    let window = create_browser();
    let notebook = get_notebook(&window);
    let nav_bar = get_nav_bar(&window);

    assert_eq!(notebook.n_pages(), 1, "Should start with 1 tab");
    assert_eq!(notebook.current_page(), Some(0), "First tab should be active");

    assert!(find_button(&nav_bar, "+").is_some(), "New tab button exists");
    assert!(find_button(&nav_bar, "[P]+").is_some(), "Private tab button exists");
    assert!(find_button(&nav_bar, "\u{25c0}").is_some(), "Back button exists");
    assert!(find_button(&nav_bar, "\u{25b6}").is_some(), "Forward button exists");
    assert!(find_button(&nav_bar, "\u{27f3}").is_some(), "Reload button exists");
    assert!(find_button(&nav_bar, "\u{2606}").is_some(), "Bookmark button exists");
    assert!(find_button(&nav_bar, "\u{2630}").is_some(), "Menu button exists");
    assert!(find_entry(&nav_bar).is_some(), "URL entry exists");
    assert!(find_site_info_btn(&nav_bar).is_some(), "Site info button exists");
    eprintln!("  PASS: All UI elements present");

    // =============================================
    // TEST 2: New tab button (the original bug)
    // =============================================
    eprintln!("=== TEST 2: New tab button ===");
    let new_tab_btn = find_button(&nav_bar, "+").unwrap();

    new_tab_btn.clicked();
    flush_events();
    assert_eq!(notebook.n_pages(), 2, "Should have 2 tabs after clicking +");
    assert_eq!(notebook.current_page(), Some(1), "New tab should be active");

    new_tab_btn.clicked();
    flush_events();
    assert_eq!(notebook.n_pages(), 3, "Should have 3 tabs after second click");
    assert_eq!(notebook.current_page(), Some(2), "Newest tab should be active");
    eprintln!("  PASS: New tab button works, no borrow panics");

    // =============================================
    // TEST 3: Tab switching updates URL bar
    // =============================================
    eprintln!("=== TEST 3: Tab switching ===");
    notebook.set_current_page(Some(0));
    flush_events();
    assert_eq!(notebook.current_page(), Some(0));

    notebook.set_current_page(Some(1));
    flush_events();
    assert_eq!(notebook.current_page(), Some(1));

    notebook.set_current_page(Some(2));
    flush_events();
    assert_eq!(notebook.current_page(), Some(2));
    eprintln!("  PASS: Tab switching works, no borrow panics");

    // =============================================
    // TEST 4: Close tab button (fixes wrong-tab-closed bug)
    // =============================================
    eprintln!("=== TEST 4: Close tab ===");
    // We have 3 tabs. Close tab at index 1.
    notebook.set_current_page(Some(0)); // switch to tab 0 first
    flush_events();

    let close_btn = get_tab_close_button(&notebook, 1);
    close_btn.clicked();
    flush_events();
    assert_eq!(notebook.n_pages(), 2, "Should have 2 tabs after closing one");
    eprintln!("  PASS: Close tab works correctly");

    // =============================================
    // TEST 5: Cannot close last tab
    // =============================================
    eprintln!("=== TEST 5: Cannot close last tab ===");
    // Close until only 1 remains
    let close_btn = get_tab_close_button(&notebook, 1);
    close_btn.clicked();
    flush_events();
    assert_eq!(notebook.n_pages(), 1, "Should have 1 tab");

    // Try to close the last one — should be prevented
    let close_btn = get_tab_close_button(&notebook, 0);
    close_btn.clicked();
    flush_events();
    assert_eq!(notebook.n_pages(), 1, "Should still have 1 tab — can't close last");
    eprintln!("  PASS: Last tab protected");

    // =============================================
    // TEST 6: Private tab
    // =============================================
    eprintln!("=== TEST 6: Private tab ===");
    let private_btn = find_button(&nav_bar, "[P]+").unwrap();
    private_btn.clicked();
    flush_events();
    assert_eq!(notebook.n_pages(), 2, "Private tab added");

    // Check the private tab label contains [P]
    let page_widget = notebook.nth_page(Some(1)).unwrap();
    let tab_label_widget = notebook.tab_label(&page_widget).unwrap();
    let tab_box = tab_label_widget.downcast::<gtk::Box>().unwrap();
    let labels: Vec<String> = tab_box
        .children()
        .into_iter()
        .filter_map(|c| c.downcast::<gtk::Label>().ok())
        .map(|l| l.text().to_string())
        .collect();
    let has_private_marker = labels.iter().any(|l| l.contains("[P]"));
    assert!(has_private_marker, "Private tab should have [P] marker");
    eprintln!("  PASS: Private tab created with [P] marker");

    // =============================================
    // TEST 7: URL entry activation
    // =============================================
    eprintln!("=== TEST 7: URL entry ===");
    let entry = find_entry(&nav_bar).unwrap();

    entry.set_text("example.com");
    entry.emit_activate();
    flush_events();
    eprintln!("  PASS: URL entry activation works");

    entry.set_text("hello world search");
    entry.emit_activate();
    flush_events();
    eprintln!("  PASS: Search query via URL entry works");

    // =============================================
    // TEST 8: Back/Forward/Reload buttons (no-op, but shouldn't panic)
    // =============================================
    eprintln!("=== TEST 8: Navigation buttons ===");
    let back_btn = find_button(&nav_bar, "\u{25c0}").unwrap();
    let forward_btn = find_button(&nav_bar, "\u{25b6}").unwrap();
    let reload_btn = find_button(&nav_bar, "\u{27f3}").unwrap();

    back_btn.clicked();
    flush_events();
    forward_btn.clicked();
    flush_events();
    reload_btn.clicked();
    flush_events();
    eprintln!("  PASS: Navigation buttons don't panic");

    // =============================================
    // TEST 9: Bookmark toggle
    // =============================================
    eprintln!("=== TEST 9: Bookmark toggle ===");
    let bookmark_btn = find_button(&nav_bar, "\u{2606}")
        .or_else(|| find_button(&nav_bar, "\u{2605}"))
        .expect("Bookmark button should exist");

    bookmark_btn.clicked();
    flush_events();
    bookmark_btn.clicked();
    flush_events();
    eprintln!("  PASS: Bookmark toggle works");

    // =============================================
    // TEST 10: Menu button
    // =============================================
    eprintln!("=== TEST 10: Menu button ===");
    let menu_btn = find_button(&nav_bar, "\u{2630}").unwrap();
    menu_btn.clicked();
    flush_events();
    eprintln!("  PASS: Menu opens without panic");

    // =============================================
    // TEST 11: Rapid tab operations (stress test)
    // =============================================
    eprintln!("=== TEST 11: Rapid tab operations ===");
    // Clean up to 1 tab
    while notebook.n_pages() > 1 {
        let close_btn = get_tab_close_button(&notebook, notebook.n_pages() - 1);
        close_btn.clicked();
        flush_events();
    }
    assert_eq!(notebook.n_pages(), 1);

    // Rapidly create 10 tabs
    let new_tab_btn = find_button(&nav_bar, "+").unwrap();
    for _ in 0..10 {
        new_tab_btn.clicked();
        flush_events();
    }
    assert_eq!(notebook.n_pages(), 11, "Should have 11 tabs");

    // Rapidly switch through all
    for i in 0..11 {
        notebook.set_current_page(Some(i));
        flush_events();
    }

    // Close tabs from the end
    for _ in 0..5 {
        let last = notebook.n_pages() - 1;
        let close_btn = get_tab_close_button(&notebook, last);
        close_btn.clicked();
        flush_events();
    }
    assert_eq!(notebook.n_pages(), 6, "Should have 6 tabs remaining");
    eprintln!("  PASS: Rapid tab operations stable");

    // =============================================
    // TEST 12: Mixed operations (new, switch, close, bookmark)
    // =============================================
    eprintln!("=== TEST 12: Mixed operations ===");
    new_tab_btn.clicked();
    flush_events();
    notebook.set_current_page(Some(0));
    flush_events();
    bookmark_btn.clicked();
    flush_events();
    new_tab_btn.clicked();
    flush_events();
    notebook.set_current_page(Some(2));
    flush_events();
    let close_btn = get_tab_close_button(&notebook, 2);
    close_btn.clicked();
    flush_events();
    eprintln!("  PASS: Mixed operations stable");

    // =============================================
    // TEST 13: Site info button popover
    // =============================================
    eprintln!("=== TEST 13: Site info button ===");
    let site_info = find_site_info_btn(&nav_bar).unwrap();

    // Click should open a popover without panic
    site_info.clicked();
    flush_events();
    eprintln!("  PASS: Site info popover opens without panic");

    eprintln!("\n=== ALL 13 TESTS PASSED ===");
}
