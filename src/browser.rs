use gtk::prelude::*;
use webkit2gtk::WebViewExt;
use std::cell::RefCell;
use std::rc::Rc;

use crate::bookmarks::BookmarkStore;
use crate::history::HistoryStore;
use crate::resource_monitor::ResourceMonitor;
use crate::tab::Tab;

const HOME_PAGE: &str = "about:blank";
const CPU_THRESHOLD: f64 = 80.0;
const MONITOR_INTERVAL_MS: u64 = 3000;

/// Shared state that can be cloned into closures independently,
/// avoiding nested RefCell borrows that cause panics.
#[derive(Clone)]
struct SharedState {
    notebook: gtk::Notebook,
    url_entry: gtk::Entry,
    bookmark_btn: gtk::Button,
    site_info_btn: gtk::Button,
    tabs: Rc<RefCell<Vec<Tab>>>,
    bookmarks: Rc<RefCell<BookmarkStore>>,
    history: Rc<RefCell<HistoryStore>>,
    monitor: Rc<RefCell<ResourceMonitor>>,
}

impl SharedState {
    fn add_tab(&self, private: bool) {
        let tab = Tab::new(private);
        tab.load_uri(HOME_PAGE);

        let page_idx = self.notebook.append_page(&tab.webview, Some(&tab.container));
        self.notebook.set_tab_reorderable(&tab.webview, true);

        // Ensure the new webview widget is visible
        tab.webview.show();

        // Connect close button
        let notebook = self.notebook.clone();
        let tabs = self.tabs.clone();
        let monitor = self.monitor.clone();
        let webview_for_close = tab.webview.clone();
        tab.close_button.connect_clicked(move |_| {
            let page_num = match notebook.page_num(&webview_for_close) {
                Some(n) => n,
                None => return,
            };
            {
                let mut tabs = tabs.borrow_mut();
                if tabs.len() <= 1 {
                    return;
                }
                if let Some(removed) = tabs.get(page_num as usize) {
                    if let Some(pid) = removed.get_pid() {
                        monitor.borrow_mut().remove_pid(pid);
                    }
                }
                if (page_num as usize) < tabs.len() {
                    tabs.remove(page_num as usize);
                }
            }
            notebook.remove_page(Some(page_num));
        });

        // Update URL bar and security indicator when page finishes loading
        let url_entry = self.url_entry.clone();
        let site_info_btn = self.site_info_btn.clone();
        let history = self.history.clone();
        let notebook_for_load = self.notebook.clone();
        let webview_for_load = tab.webview.clone();
        WebViewExt::connect_load_changed(&tab.webview, move |wv, event| {
            if event == webkit2gtk::LoadEvent::Finished {
                let current_page = notebook_for_load.current_page();
                let my_page = notebook_for_load.page_num(&webview_for_load);
                if current_page == my_page {
                    if let Some(uri) = WebViewExt::uri(wv) {
                        url_entry.set_text(&uri);
                        update_site_info_button(&site_info_btn, wv);
                    }
                }
                if let Some(uri) = WebViewExt::uri(wv) {
                    let title = WebViewExt::title(wv)
                        .map(|t| t.to_string())
                        .unwrap_or_default();
                    history.borrow_mut().record(&title, &uri);
                }
            }
        });

        self.tabs.borrow_mut().push(tab);

        self.notebook.set_current_page(Some(page_idx as u32));
    }

    fn current_tab_index(&self) -> Option<usize> {
        self.notebook.current_page().map(|p| p as usize)
    }

    fn with_current_tab<F>(&self, f: F)
    where
        F: FnOnce(&Tab),
    {
        if let Some(idx) = self.current_tab_index() {
            let tabs = self.tabs.borrow();
            if let Some(tab) = tabs.get(idx) {
                f(tab);
            }
        }
    }

    fn update_bookmark_icon(&self) {
        let bookmarks = self.bookmarks.borrow();
        if let Some(idx) = self.current_tab_index() {
            let tabs = self.tabs.borrow();
            if let Some(tab) = tabs.get(idx) {
                if let Some(uri) = tab.current_uri() {
                    if bookmarks.is_bookmarked(&uri) {
                        self.bookmark_btn.set_label("\u{2605}");
                        return;
                    }
                }
            }
        }
        self.bookmark_btn.set_label("\u{2606}");
    }

    fn update_site_info_for_current_tab(&self) {
        if let Some(idx) = self.current_tab_index() {
            let tabs = self.tabs.borrow();
            if let Some(tab) = tabs.get(idx) {
                update_site_info_button(&self.site_info_btn, &tab.webview);
                return;
            }
        }
        self.site_info_btn.set_label("\u{24d8}"); // info circle
        self.site_info_btn.set_tooltip_text(Some("No page loaded"));
    }
}

/// Update the site info button icon based on current page TLS state.
fn update_site_info_button(btn: &gtk::Button, wv: &webkit2gtk::WebView) {
    let uri_str = WebViewExt::uri(wv)
        .map(|u| u.to_string())
        .unwrap_or_default();

    if uri_str.starts_with("https://") {
        if let Some((_cert, flags)) = wv.tls_info() {
            if flags.is_empty() {
                // Valid certificate, no errors
                btn.set_label("\u{1f512}"); // lock
                btn.set_tooltip_text(Some("Connection is secure (HTTPS)"));
                btn.style_context().remove_class("site-info-insecure");
                btn.style_context().add_class("site-info-secure");
            } else {
                // Certificate has errors
                btn.set_label("\u{26a0}"); // warning
                btn.set_tooltip_text(Some("Certificate has errors"));
                btn.style_context().remove_class("site-info-secure");
                btn.style_context().add_class("site-info-insecure");
            }
        } else {
            btn.set_label("\u{1f512}"); // lock (HTTPS but no TLS info yet)
            btn.set_tooltip_text(Some("HTTPS connection"));
            btn.style_context().remove_class("site-info-insecure");
            btn.style_context().add_class("site-info-secure");
        }
    } else if uri_str.starts_with("http://") {
        btn.set_label("\u{26a0}"); // warning
        btn.set_tooltip_text(Some("Not secure - HTTP connection"));
        btn.style_context().remove_class("site-info-secure");
        btn.style_context().add_class("site-info-insecure");
    } else {
        btn.set_label("\u{24d8}"); // info
        btn.set_tooltip_text(Some("Internal page"));
        btn.style_context().remove_class("site-info-secure");
        btn.style_context().remove_class("site-info-insecure");
    }
}

/// Build the TLS certificate detail text, Chrome-style.
fn build_site_info_text(wv: &webkit2gtk::WebView) -> String {
    use gtk::gio::prelude::*;

    let uri_str = WebViewExt::uri(wv)
        .map(|u| u.to_string())
        .unwrap_or_else(|| "about:blank".to_string());

    let mut text = String::new();

    // Extract hostname
    let host = url::Url::parse(&uri_str)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.to_string()))
        .unwrap_or_else(|| uri_str.clone());

    text.push_str(&format!("Site: {}\n\n", host));

    // Connection security
    if uri_str.starts_with("https://") {
        if let Some((cert, flags)) = wv.tls_info() {
            if flags.is_empty() {
                text.push_str("Connection: Secure (HTTPS)\n");
                text.push_str("Certificate: Valid\n\n");
            } else {
                text.push_str("Connection: HTTPS with errors\n");
                text.push_str("Certificate issues:\n");
                let flag_type = gtk::gio::TlsCertificateFlags::empty();
                let _ = flag_type; // used for type reference
                if flags.contains(gtk::gio::TlsCertificateFlags::UNKNOWN_CA) {
                    text.push_str("  - Unknown certificate authority\n");
                }
                if flags.contains(gtk::gio::TlsCertificateFlags::BAD_IDENTITY) {
                    text.push_str("  - Certificate name mismatch\n");
                }
                if flags.contains(gtk::gio::TlsCertificateFlags::EXPIRED) {
                    text.push_str("  - Certificate has expired\n");
                }
                if flags.contains(gtk::gio::TlsCertificateFlags::NOT_ACTIVATED) {
                    text.push_str("  - Certificate not yet valid\n");
                }
                if flags.contains(gtk::gio::TlsCertificateFlags::INSECURE) {
                    text.push_str("  - Uses insecure algorithm\n");
                }
                if flags.contains(gtk::gio::TlsCertificateFlags::GENERIC_ERROR) {
                    text.push_str("  - Generic certificate error\n");
                }
                text.push('\n');
            }

            // Certificate details
            text.push_str("--- Certificate Details ---\n\n");

            if let Some(subject) = cert.subject_name() {
                text.push_str(&format!("Subject: {}\n", subject));
            }

            if let Some(issuer_name) = cert.issuer_name() {
                text.push_str(&format!("Issuer: {}\n", issuer_name));
            }

            if let Some(valid_from) = cert.not_valid_before() {
                if let Ok(formatted) = valid_from.format("%Y-%m-%d %H:%M:%S UTC") {
                    text.push_str(&format!("Valid from: {}\n", formatted));
                }
            }

            if let Some(valid_to) = cert.not_valid_after() {
                if let Ok(formatted) = valid_to.format("%Y-%m-%d %H:%M:%S UTC") {
                    text.push_str(&format!("Valid until: {}\n", formatted));
                }
            }

            // DNS names (SANs)
            let dns = cert.dns_names();
            if !dns.is_empty() {
                text.push_str("\nSubject Alt Names:\n");
                for name_bytes in &dns {
                    if let Ok(name) = std::str::from_utf8(name_bytes) {
                        text.push_str(&format!("  {}\n", name));
                    }
                }
            }

            // Issuer chain
            let mut issuer_cert = cert.issuer();
            let mut depth = 1;
            while let Some(ic) = issuer_cert {
                text.push_str(&format!("\n--- Issuer Certificate #{} ---\n", depth));
                if let Some(subj) = ic.subject_name() {
                    text.push_str(&format!("Subject: {}\n", subj));
                }
                if let Some(iss) = ic.issuer_name() {
                    text.push_str(&format!("Issuer: {}\n", iss));
                }
                if let Some(valid_to) = ic.not_valid_after() {
                    if let Ok(formatted) = valid_to.format("%Y-%m-%d %H:%M:%S UTC") {
                        text.push_str(&format!("Valid until: {}\n", formatted));
                    }
                }
                issuer_cert = ic.issuer();
                depth += 1;
                if depth > 5 {
                    text.push_str("\n(chain truncated)\n");
                    break;
                }
            }
        } else {
            text.push_str("Connection: HTTPS\n");
            text.push_str("Certificate info not available yet.\n");
        }
    } else if uri_str.starts_with("http://") {
        text.push_str("Connection: Not secure (HTTP)\n\n");
        text.push_str("This site does not use encryption.\n");
        text.push_str("Information you send (passwords, messages,\n");
        text.push_str("credit cards) could be seen by others.\n");
    } else {
        text.push_str("Internal browser page.\n");
    }

    text
}

pub struct Browser;

impl Browser {
    pub fn new(app: &gtk::Application) {
        let window = gtk::ApplicationWindow::new(app);
        window.set_title("Fuji");
        window.set_default_size(1200, 800);

        // Set window icon from embedded SVG
        const ICON_SVG: &[u8] = include_bytes!("../assets/fuji-icon.svg");
        let icon_loader = gdk::gdk_pixbuf::PixbufLoader::with_type("svg").unwrap();
        icon_loader.write(ICON_SVG).ok();
        icon_loader.close().ok();
        if let Some(pixbuf) = icon_loader.pixbuf() {
            window.set_icon(Some(&pixbuf));
        }

        let css = gtk::CssProvider::new();
        css.load_from_data(CSS.as_bytes()).ok();
        gtk::StyleContext::add_provider_for_screen(
            &gdk::Screen::default().unwrap(),
            &css,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );

        // Navigation bar
        let nav_bar = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        nav_bar.set_margin_start(4);
        nav_bar.set_margin_end(4);
        nav_bar.set_margin_top(4);
        nav_bar.set_margin_bottom(2);

        let back_btn = gtk::Button::with_label("\u{25c0}");
        back_btn.set_tooltip_text(Some("Back"));
        let forward_btn = gtk::Button::with_label("\u{25b6}");
        forward_btn.set_tooltip_text(Some("Forward"));
        let reload_btn = gtk::Button::with_label("\u{27f3}");
        reload_btn.set_tooltip_text(Some("Reload"));

        // Site info button (lock / warning icon) — like Chrome's padlock
        let site_info_btn = gtk::Button::with_label("\u{24d8}");
        site_info_btn.set_tooltip_text(Some("View site information"));
        site_info_btn.style_context().add_class("site-info-btn");
        site_info_btn.set_relief(gtk::ReliefStyle::None);

        let url_entry = gtk::Entry::new();
        url_entry.set_hexpand(true);
        url_entry.set_placeholder_text(Some("Enter URL or search..."));

        let bookmark_btn = gtk::Button::with_label("\u{2606}");
        bookmark_btn.set_tooltip_text(Some("Bookmark this page"));

        let new_tab_btn = gtk::Button::with_label("+");
        new_tab_btn.set_tooltip_text(Some("New tab"));
        let private_tab_btn = gtk::Button::with_label("[P]+");
        private_tab_btn.set_tooltip_text(Some("New private tab"));
        let menu_btn = gtk::Button::with_label("\u{2630}");
        menu_btn.set_tooltip_text(Some("Menu"));

        // URL box: [site_info_btn | url_entry] grouped together
        let url_box = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        url_box.style_context().add_class("url-bar-box");
        url_box.pack_start(&site_info_btn, false, false, 0);
        url_box.pack_start(&url_entry, true, true, 0);
        url_box.set_hexpand(true);

        nav_bar.pack_start(&back_btn, false, false, 0);
        nav_bar.pack_start(&forward_btn, false, false, 0);
        nav_bar.pack_start(&reload_btn, false, false, 0);
        nav_bar.pack_start(&url_box, true, true, 4);
        nav_bar.pack_start(&bookmark_btn, false, false, 0);
        nav_bar.pack_start(&new_tab_btn, false, false, 0);
        nav_bar.pack_start(&private_tab_btn, false, false, 0);
        nav_bar.pack_end(&menu_btn, false, false, 0);

        let notebook = gtk::Notebook::new();
        notebook.set_scrollable(true);
        notebook.set_show_border(false);

        let vbox = gtk::Box::new(gtk::Orientation::Vertical, 0);
        vbox.pack_start(&nav_bar, false, false, 0);
        vbox.pack_start(&notebook, true, true, 0);

        window.add(&vbox);

        let state = SharedState {
            notebook,
            url_entry,
            bookmark_btn,
            site_info_btn: site_info_btn.clone(),
            tabs: Rc::new(RefCell::new(Vec::new())),
            bookmarks: Rc::new(RefCell::new(BookmarkStore::load())),
            history: Rc::new(RefCell::new(HistoryStore::load())),
            monitor: Rc::new(RefCell::new(ResourceMonitor::new(CPU_THRESHOLD))),
        };

        // --- Connect all signals ---

        // URL entry
        {
            let s = state.clone();
            state.url_entry.connect_activate(move |entry| {
                let uri = entry.text().to_string();
                s.with_current_tab(|tab| tab.load_uri(&uri));
            });
        }

        // Back
        {
            let s = state.clone();
            back_btn.connect_clicked(move |_| {
                s.with_current_tab(|tab| tab.go_back());
            });
        }

        // Forward
        {
            let s = state.clone();
            forward_btn.connect_clicked(move |_| {
                s.with_current_tab(|tab| tab.go_forward());
            });
        }

        // Reload
        {
            let s = state.clone();
            reload_btn.connect_clicked(move |_| {
                s.with_current_tab(|tab| tab.reload());
            });
        }

        // Site info button — show TLS/certificate popover
        {
            let s = state.clone();
            site_info_btn.connect_clicked(move |btn| {
                let popover = gtk::Popover::new(Some(btn));
                popover.set_position(gtk::PositionType::Bottom);

                let vbox = gtk::Box::new(gtk::Orientation::Vertical, 8);
                vbox.set_margin_start(12);
                vbox.set_margin_end(12);
                vbox.set_margin_top(12);
                vbox.set_margin_bottom(12);

                // Header
                let header = gtk::Label::new(None);
                header.set_markup("<b>Connection Info</b>");
                header.set_xalign(0.0);
                vbox.pack_start(&header, false, false, 0);

                let separator = gtk::Separator::new(gtk::Orientation::Horizontal);
                vbox.pack_start(&separator, false, false, 0);

                // Get current tab's webview and build info text
                let info_text = {
                    let tabs = s.tabs.borrow();
                    if let Some(idx) = s.current_tab_index() {
                        if let Some(tab) = tabs.get(idx) {
                            build_site_info_text(&tab.webview)
                        } else {
                            "No page loaded.".to_string()
                        }
                    } else {
                        "No page loaded.".to_string()
                    }
                };

                let info_label = gtk::Label::new(Some(&info_text));
                info_label.set_xalign(0.0);
                info_label.set_selectable(true);
                info_label.set_line_wrap(true);
                info_label.set_max_width_chars(50);
                info_label.style_context().add_class("site-info-text");

                let scrolled = gtk::ScrolledWindow::new(
                    gtk::Adjustment::NONE,
                    gtk::Adjustment::NONE,
                );
                scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
                scrolled.set_max_content_height(400);
                scrolled.set_propagate_natural_height(true);
                scrolled.add(&info_label);

                vbox.pack_start(&scrolled, true, true, 0);

                popover.add(&vbox);
                popover.show_all();
            });
        }

        // Bookmark toggle
        {
            let s = state.clone();
            state.bookmark_btn.connect_clicked(move |_| {
                if let Some(idx) = s.current_tab_index() {
                    let tabs = s.tabs.borrow();
                    if let Some(tab) = tabs.get(idx) {
                        if let Some(url) = tab.current_uri() {
                            let title = tab.current_title().unwrap_or_else(|| url.clone());
                            drop(tabs);
                            let mut bookmarks = s.bookmarks.borrow_mut();
                            if bookmarks.is_bookmarked(&url) {
                                bookmarks.remove(&url);
                                s.bookmark_btn.set_label("\u{2606}");
                            } else {
                                bookmarks.add(&title, &url, None);
                                s.bookmark_btn.set_label("\u{2605}");
                            }
                        }
                    }
                }
            });
        }

        // New tab button
        {
            let s = state.clone();
            new_tab_btn.connect_clicked(move |_| {
                s.add_tab(false);
            });
        }

        // Private tab button
        {
            let s = state.clone();
            private_tab_btn.connect_clicked(move |_| {
                s.add_tab(true);
            });
        }

        // Menu
        {
            let s = state.clone();
            menu_btn.connect_clicked(move |btn| {
                let menu = gtk::Menu::new();

                let bookmarks_item = gtk::MenuItem::with_label("Bookmarks");
                let bookmarks_menu = gtk::Menu::new();
                {
                    let store = s.bookmarks.borrow();
                    if store.list().is_empty() {
                        let empty = gtk::MenuItem::with_label("(no bookmarks)");
                        empty.set_sensitive(false);
                        bookmarks_menu.append(&empty);
                    } else {
                        for bm in store.list() {
                            let display = if bm.title.is_empty() {
                                bm.url.clone()
                            } else {
                                format!("{} - {}", bm.title, bm.url)
                            };
                            let item = gtk::MenuItem::with_label(&display);
                            let url = bm.url.clone();
                            let s2 = s.clone();
                            item.connect_activate(move |_| {
                                s2.with_current_tab(|tab| tab.load_uri(&url));
                            });
                            bookmarks_menu.append(&item);
                        }
                    }
                }
                bookmarks_item.set_submenu(Some(&bookmarks_menu));
                menu.append(&bookmarks_item);

                let history_item = gtk::MenuItem::with_label("History");
                let history_menu = gtk::Menu::new();
                {
                    let store = s.history.borrow();
                    if store.entries.is_empty() {
                        let empty = gtk::MenuItem::with_label("(no history)");
                        empty.set_sensitive(false);
                        history_menu.append(&empty);
                    } else {
                        for entry in store.entries.iter().rev().take(20) {
                            let display = if entry.title.is_empty() {
                                entry.url.clone()
                            } else {
                                format!("{} - {}", entry.title, entry.url)
                            };
                            let item = gtk::MenuItem::with_label(&display);
                            let url = entry.url.clone();
                            let s2 = s.clone();
                            item.connect_activate(move |_| {
                                s2.with_current_tab(|tab| tab.load_uri(&url));
                            });
                            history_menu.append(&item);
                        }
                    }

                    history_menu.append(&gtk::SeparatorMenuItem::new());

                    let clear_item = gtk::MenuItem::with_label("Clear History");
                    let s2 = s.clone();
                    clear_item.connect_activate(move |_| {
                        s2.history.borrow_mut().clear();
                    });
                    history_menu.append(&clear_item);
                }
                history_item.set_submenu(Some(&history_menu));
                menu.append(&history_item);

                menu.append(&gtk::SeparatorMenuItem::new());

                let private_item = gtk::MenuItem::with_label("New Private Tab");
                let s2 = s.clone();
                private_item.connect_activate(move |_| {
                    s2.add_tab(true);
                });
                menu.append(&private_item);

                menu.show_all();
                menu.popup_at_widget(
                    btn,
                    gdk::Gravity::SouthWest,
                    gdk::Gravity::NorthWest,
                    None,
                );
            });
        }

        // Tab switch — update URL bar, bookmark icon, and site info
        {
            let s = state.clone();
            state.notebook.connect_switch_page(move |_, _, page_num| {
                let tabs = s.tabs.borrow();
                if let Some(tab) = tabs.get(page_num as usize) {
                    if let Some(uri) = tab.current_uri() {
                        s.url_entry.set_text(&uri);
                    } else {
                        s.url_entry.set_text("");
                    }
                    update_site_info_button(&s.site_info_btn, &tab.webview);
                }
                drop(tabs);
                s.update_bookmark_icon();
            });
        }

        // Keyboard shortcuts
        {
            let s = state.clone();
            window.connect_key_press_event(move |_, event| {
                let keyval = event.keyval();
                let mods = event.state();
                let ctrl = mods.contains(gdk::ModifierType::CONTROL_MASK);

                if ctrl {
                    match keyval {
                        gdk::keys::constants::t => {
                            s.add_tab(false);
                            return gtk::glib::Propagation::Stop;
                        }
                        gdk::keys::constants::w => {
                            if let Some(page) = s.notebook.current_page() {
                                {
                                    let mut tabs = s.tabs.borrow_mut();
                                    if tabs.len() <= 1 {
                                        return gtk::glib::Propagation::Stop;
                                    }
                                    if let Some(removed) = tabs.get(page as usize) {
                                        if let Some(pid) = removed.get_pid() {
                                            s.monitor.borrow_mut().remove_pid(pid);
                                        }
                                    }
                                    if (page as usize) < tabs.len() {
                                        tabs.remove(page as usize);
                                    }
                                }
                                s.notebook.remove_page(Some(page));
                            }
                            return gtk::glib::Propagation::Stop;
                        }
                        gdk::keys::constants::l => {
                            s.url_entry.grab_focus();
                            s.url_entry.select_region(0, -1);
                            return gtk::glib::Propagation::Stop;
                        }
                        gdk::keys::constants::r => {
                            s.with_current_tab(|tab| tab.reload());
                            return gtk::glib::Propagation::Stop;
                        }
                        gdk::keys::constants::d => {
                            if let Some(idx) = s.current_tab_index() {
                                let tabs = s.tabs.borrow();
                                if let Some(tab) = tabs.get(idx) {
                                    if let Some(url) = tab.current_uri() {
                                        let title =
                                            tab.current_title().unwrap_or_else(|| url.clone());
                                        drop(tabs);
                                        let mut bookmarks = s.bookmarks.borrow_mut();
                                        if bookmarks.is_bookmarked(&url) {
                                            bookmarks.remove(&url);
                                        } else {
                                            bookmarks.add(&title, &url, None);
                                        }
                                        drop(bookmarks);
                                        s.update_bookmark_icon();
                                    }
                                }
                            }
                            return gtk::glib::Propagation::Stop;
                        }
                        _ => {}
                    }
                }
                gtk::glib::Propagation::Proceed
            });
        }

        // Start resource monitor
        {
            let s = state.clone();
            gtk::glib::timeout_add_local(
                std::time::Duration::from_millis(MONITOR_INTERVAL_MS),
                move || {
                    let tabs = s.tabs.borrow();
                    let pids: Vec<u32> = tabs.iter().filter_map(|t| t.get_pid()).collect();
                    drop(tabs);

                    if !pids.is_empty() {
                        let mut monitor = s.monitor.borrow_mut();
                        let (_stats, over_threshold) = monitor.check_processes(&pids);

                        for pid in over_threshold {
                            eprintln!("[Fuji] Killing high-CPU process: PID {}", pid);
                            ResourceMonitor::kill_process(pid);
                            monitor.remove_pid(pid);
                        }
                    }

                    gtk::glib::ControlFlow::Continue
                },
            );
        }

        // Open initial tab
        state.add_tab(false);

        window.show_all();
    }
}

const CSS: &str = r#"
window {
    background-color: #1a1a2e;
}

notebook tab {
    padding: 4px 8px;
    background-color: #16213e;
    color: #e0e0e0;
    border: none;
    min-width: 120px;
}

notebook tab:checked {
    background-color: #0f3460;
}

notebook tab label {
    color: #e0e0e0;
}

entry {
    background-color: #16213e;
    color: #e0e0e0;
    border: 1px solid #0f3460;
    border-radius: 0 4px 4px 0;
    padding: 4px 8px;
}

button {
    background-color: transparent;
    color: #e0e0e0;
    border: none;
    padding: 4px 8px;
    min-width: 0;
}

button:hover {
    background-color: #0f3460;
}

.tab-close {
    padding: 0;
    min-width: 0;
    min-height: 0;
}

.url-bar-box {
    border: 1px solid #0f3460;
    border-radius: 4px;
    background-color: #16213e;
}

.url-bar-box entry {
    border: none;
    border-radius: 0 4px 4px 0;
}

.site-info-btn {
    padding: 2px 6px;
    min-width: 0;
    border-radius: 4px 0 0 4px;
    border: none;
    font-size: 14px;
}

.site-info-secure {
    color: #4caf50;
}

.site-info-insecure {
    color: #f44336;
}

.site-info-text {
    font-family: monospace;
    font-size: 11px;
    color: #e0e0e0;
}

popover {
    background-color: #16213e;
    color: #e0e0e0;
    border: 1px solid #0f3460;
}

popover label {
    color: #e0e0e0;
}

menu {
    background-color: #16213e;
    color: #e0e0e0;
}

menuitem:hover {
    background-color: #0f3460;
}
"#;
