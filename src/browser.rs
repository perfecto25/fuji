use gtk::prelude::*;
use webkit2gtk::WebViewExt;
use std::cell::RefCell;
use std::rc::Rc;

use crate::bookmarks::BookmarkStore;
use crate::history::HistoryStore;
use crate::resource_monitor::ResourceMonitor;
use crate::tab::Tab;
use crate::themes::{generate_disco_css, Theme};

const HOME_PAGE: &str = "about:blank";
const CPU_THRESHOLD: f64 = 80.0;
const MONITOR_INTERVAL_MS: u64 = 3000;

/// Shared state that can be cloned into closures independently.
#[derive(Clone)]
struct SharedState {
    app: gtk::Application,
    notebook: gtk::Notebook,
    url_entry: gtk::Entry,
    bookmark_btn: gtk::Button,
    site_info_btn: gtk::Button,
    tabs: Rc<RefCell<Vec<Tab>>>,
    bookmarks: Rc<RefCell<BookmarkStore>>,
    history: Rc<RefCell<HistoryStore>>,
    monitor: Rc<RefCell<ResourceMonitor>>,
    css_provider: gtk::CssProvider,
    disco_active: Rc<RefCell<bool>>,
}

impl SharedState {
    fn add_tab(&self, private: bool) {
        let tab = Tab::new(private);
        tab.load_uri(HOME_PAGE);

        let page_idx = self.notebook.append_page(&tab.webview, Some(&tab.container));
        self.notebook.set_tab_reorderable(&tab.webview, true);
        tab.webview.show();

        // Close button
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

        // Update URL bar / security indicator on load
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

        // Right-click context menu on the tab header (tear out / duplicate)
        {
            let tabs_rc = self.tabs.clone();
            let notebook_rc = self.notebook.clone();
            let app_rc = self.app.clone();
            let monitor_rc = self.monitor.clone();
            let webview_rc = tab.webview.clone();
            let is_private = tab.is_private;

            tab.container
                .connect_button_press_event(move |_, event| {
                    if event.button() != 3 {
                        return gtk::glib::Propagation::Proceed;
                    }

                    let uri = WebViewExt::uri(&webview_rc)
                        .map(|u| u.to_string())
                        .unwrap_or_default();

                    let menu = gtk::Menu::new();

                    // "Open Tab in New Window"
                    let open_item =
                        gtk::MenuItem::with_label("Open Tab in New Window");
                    open_item.set_sensitive(tabs_rc.borrow().len() > 1);
                    {
                        let app_c = app_rc.clone();
                        let notebook_c = notebook_rc.clone();
                        let tabs_c = tabs_rc.clone();
                        let monitor_c = monitor_rc.clone();
                        let webview_c = webview_rc.clone();
                        let url = uri.clone();
                        open_item.connect_activate(move |_| {
                            // Remove from current window
                            if let Some(page_num) = notebook_c.page_num(&webview_c) {
                                {
                                    let mut tabs = tabs_c.borrow_mut();
                                    if let Some(t) = tabs.get(page_num as usize) {
                                        if let Some(pid) = t.get_pid() {
                                            monitor_c.borrow_mut().remove_pid(pid);
                                        }
                                    }
                                    if (page_num as usize) < tabs.len() {
                                        tabs.remove(page_num as usize);
                                    }
                                }
                                notebook_c.remove_page(Some(page_num));
                            }
                            let nav = if url.is_empty() || url == "about:blank" {
                                None
                            } else {
                                Some(url.clone())
                            };
                            Browser::new_with(&app_c, nav, is_private);
                        });
                    }
                    menu.append(&open_item);

                    menu.append(&gtk::SeparatorMenuItem::new());

                    // "Duplicate Tab"
                    let dup_item = gtk::MenuItem::with_label("Duplicate Tab");
                    {
                        let app_c = app_rc.clone();
                        let url = uri.clone();
                        dup_item.connect_activate(move |_| {
                            let nav = if url.is_empty() || url == "about:blank" {
                                None
                            } else {
                                Some(url.clone())
                            };
                            Browser::new_with(&app_c, nav, is_private);
                        });
                    }
                    menu.append(&dup_item);

                    menu.show_all();
                    menu.popup_at_pointer(None::<&gdk::Event>);
                    gtk::glib::Propagation::Stop
                });
        }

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
        self.site_info_btn.set_label("\u{24d8}");
        self.site_info_btn.set_tooltip_text(Some("No page loaded"));
    }
}

fn update_site_info_button(btn: &gtk::Button, wv: &webkit2gtk::WebView) {
    let uri_str = WebViewExt::uri(wv)
        .map(|u| u.to_string())
        .unwrap_or_default();

    if uri_str.starts_with("https://") {
        if let Some((_cert, flags)) = wv.tls_info() {
            if flags.is_empty() {
                btn.set_label("\u{1f512}");
                btn.set_tooltip_text(Some("Connection is secure (HTTPS)"));
                btn.style_context().remove_class("site-info-insecure");
                btn.style_context().add_class("site-info-secure");
            } else {
                btn.set_label("\u{26a0}");
                btn.set_tooltip_text(Some("Certificate has errors"));
                btn.style_context().remove_class("site-info-secure");
                btn.style_context().add_class("site-info-insecure");
            }
        } else {
            btn.set_label("\u{1f512}");
            btn.set_tooltip_text(Some("HTTPS connection"));
            btn.style_context().remove_class("site-info-insecure");
            btn.style_context().add_class("site-info-secure");
        }
    } else if uri_str.starts_with("http://") {
        btn.set_label("\u{26a0}");
        btn.set_tooltip_text(Some("Not secure - HTTP connection"));
        btn.style_context().remove_class("site-info-secure");
        btn.style_context().add_class("site-info-insecure");
    } else {
        btn.set_label("\u{24d8}");
        btn.set_tooltip_text(Some("Internal page"));
        btn.style_context().remove_class("site-info-secure");
        btn.style_context().remove_class("site-info-insecure");
    }
}

fn build_site_info_text(wv: &webkit2gtk::WebView) -> String {
    use gtk::gio::prelude::*;

    let uri_str = WebViewExt::uri(wv)
        .map(|u| u.to_string())
        .unwrap_or_else(|| "about:blank".to_string());

    let mut text = String::new();

    let host = url::Url::parse(&uri_str)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.to_string()))
        .unwrap_or_else(|| uri_str.clone());

    text.push_str(&format!("Site: {}\n\n", host));

    if uri_str.starts_with("https://") {
        if let Some((cert, flags)) = wv.tls_info() {
            if flags.is_empty() {
                text.push_str("Connection: Secure (HTTPS)\n");
                text.push_str("Certificate: Valid\n\n");
            } else {
                text.push_str("Connection: HTTPS with errors\n");
                text.push_str("Certificate issues:\n");
                let flag_type = gtk::gio::TlsCertificateFlags::empty();
                let _ = flag_type;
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

            let dns = cert.dns_names();
            if !dns.is_empty() {
                text.push_str("\nSubject Alt Names:\n");
                for name_bytes in &dns {
                    if let Ok(name) = std::str::from_utf8(name_bytes) {
                        text.push_str(&format!("  {}\n", name));
                    }
                }
            }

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
        Self::new_with(app, None, false);
    }

    /// Open a new browser window, optionally navigating to `initial_url`.
    pub fn new_with(
        app: &gtk::Application,
        initial_url: Option<String>,
        private: bool,
    ) {
        let window = gtk::ApplicationWindow::new(app);
        window.set_title("Fuji");
        window.set_default_size(1200, 800);

        // Window icon
        const ICON_SVG: &[u8] = include_bytes!("../assets/fuji-icon.svg");
        let icon_loader = gdk::gdk_pixbuf::PixbufLoader::with_type("svg").unwrap();
        icon_loader.write(ICON_SVG).ok();
        icon_loader.close().ok();
        if let Some(pixbuf) = icon_loader.pixbuf() {
            window.set_icon(Some(&pixbuf));
        }

        // Theme / CSS
        let current_theme = Theme::load();
        let css = gtk::CssProvider::new();
        css.load_from_data(current_theme.css().as_bytes()).ok();
        gtk::StyleContext::add_provider_for_screen(
            &gdk::Screen::default().unwrap(),
            &css,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );

        // Disco state
        let disco_active = Rc::new(RefCell::new(matches!(current_theme, Theme::Disco)));
        let disco_angle: Rc<RefCell<f64>> = Rc::new(RefCell::new(0.0));
        let disco_phase: Rc<RefCell<usize>> = Rc::new(RefCell::new(0));
        let disco_ball_running = Rc::new(RefCell::new(false));
        let disco_css_running = Rc::new(RefCell::new(false));

        let disco_ball = gtk::DrawingArea::new();
        disco_ball.set_size_request(36, 36);
        disco_ball.set_no_show_all(true);
        {
            let angle = disco_angle.clone();
            disco_ball.connect_draw(move |da, cr| {
                let w = da.allocated_width() as f64;
                let h = da.allocated_height() as f64;
                draw_disco_ball(cr, w, h, *angle.borrow());
                gtk::glib::Propagation::Proceed
            });
        }

        // ── Navigation bar ────────────────────────────────────────────────
        let nav_bar = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        nav_bar.style_context().add_class("navbar");
        nav_bar.set_margin_start(8);
        nav_bar.set_margin_end(8);
        nav_bar.set_margin_top(6);
        nav_bar.set_margin_bottom(6);

        let make_nav_btn = |label: &str, tip: &str| {
            let b = gtk::Button::with_label(label);
            b.set_tooltip_text(Some(tip));
            b.set_relief(gtk::ReliefStyle::None);
            b
        };

        let back_btn    = make_nav_btn("\u{2190}", "Back");          // ←
        let forward_btn = make_nav_btn("\u{2192}", "Forward");       // →
        let reload_btn  = make_nav_btn("\u{21bb}", "Reload");        // ↻

        let site_info_btn = gtk::Button::with_label("\u{24d8}");
        site_info_btn.set_tooltip_text(Some("View site information"));
        site_info_btn.style_context().add_class("site-info-btn");
        site_info_btn.set_relief(gtk::ReliefStyle::None);

        let url_entry = gtk::Entry::new();
        url_entry.set_hexpand(true);
        url_entry.set_placeholder_text(Some("Search or enter address"));

        let bookmark_btn    = make_nav_btn("\u{2606}", "Bookmark this page");
        let new_tab_btn     = make_nav_btn("+",        "New tab");
        let private_tab_btn = make_nav_btn("[P]",      "New private tab");
        let menu_btn        = make_nav_btn("\u{22ee}",  "Menu");  // ⋮

        // URL pill: [site_info_btn | url_entry]
        let url_box = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        url_box.style_context().add_class("url-bar-box");
        url_box.pack_start(&site_info_btn, false, false, 0);
        url_box.pack_start(&url_entry, true, true, 0);
        url_box.set_hexpand(true);

        nav_bar.pack_start(&back_btn,    false, false, 0);
        nav_bar.pack_start(&forward_btn, false, false, 0);
        nav_bar.pack_start(&reload_btn,  false, false, 0);
        nav_bar.pack_start(&url_box,     true,  true,  6);
        nav_bar.pack_start(&bookmark_btn,    false, false, 0);
        nav_bar.pack_start(&new_tab_btn,     false, false, 0);
        nav_bar.pack_start(&private_tab_btn, false, false, 0);
        nav_bar.pack_end(&menu_btn,    false, false, 0);
        nav_bar.pack_end(&disco_ball,  false, false, 4);

        let notebook = gtk::Notebook::new();
        notebook.set_scrollable(true);
        notebook.set_show_border(false);

        let vbox = gtk::Box::new(gtk::Orientation::Vertical, 0);
        vbox.pack_start(&nav_bar,   false, false, 0);
        vbox.pack_start(&notebook,  true,  true,  0);

        window.add(&vbox);

        let state = SharedState {
            app: app.clone(),
            notebook,
            url_entry,
            bookmark_btn,
            site_info_btn: site_info_btn.clone(),
            tabs: Rc::new(RefCell::new(Vec::new())),
            bookmarks: Rc::new(RefCell::new(BookmarkStore::load())),
            history: Rc::new(RefCell::new(HistoryStore::load())),
            monitor: Rc::new(RefCell::new(ResourceMonitor::new(CPU_THRESHOLD))),
            css_provider: css,
            disco_active,
        };

        // ── Signals ───────────────────────────────────────────────────────

        // URL entry
        {
            let s = state.clone();
            state.url_entry.connect_activate(move |entry| {
                let uri = entry.text().to_string();
                s.with_current_tab(|tab| tab.load_uri(&uri));
            });
        }

        // Back / Forward / Reload
        { let s = state.clone(); back_btn.connect_clicked(move |_| { s.with_current_tab(|t| t.go_back()); }); }
        { let s = state.clone(); forward_btn.connect_clicked(move |_| { s.with_current_tab(|t| t.go_forward()); }); }
        { let s = state.clone(); reload_btn.connect_clicked(move |_| { s.with_current_tab(|t| t.reload()); }); }

        // Site info popover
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

                let header = gtk::Label::new(None);
                header.set_markup("<b>Connection Info</b>");
                header.set_xalign(0.0);
                vbox.pack_start(&header, false, false, 0);
                vbox.pack_start(&gtk::Separator::new(gtk::Orientation::Horizontal), false, false, 0);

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

                let scrolled = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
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

        // New tab / Private tab
        { let s = state.clone(); new_tab_btn.connect_clicked(move |_| { s.add_tab(false); }); }
        { let s = state.clone(); private_tab_btn.connect_clicked(move |_| { s.add_tab(true); }); }

        // Menu
        {
            let s = state.clone();
            let disco_ball_m      = disco_ball.clone();
            let disco_angle_m     = disco_angle.clone();
            let disco_phase_m     = disco_phase.clone();
            let disco_ball_run_m  = disco_ball_running.clone();
            let disco_css_run_m   = disco_css_running.clone();
            menu_btn.connect_clicked(move |btn| {
                let menu = gtk::Menu::new();

                // Bookmarks submenu
                let bk_item = gtk::MenuItem::with_label("Bookmarks");
                let bk_menu = gtk::Menu::new();
                {
                    let store = s.bookmarks.borrow();
                    if store.list().is_empty() {
                        let e = gtk::MenuItem::with_label("(no bookmarks)");
                        e.set_sensitive(false);
                        bk_menu.append(&e);
                    } else {
                        for bm in store.list() {
                            let display = if bm.title.is_empty() { bm.url.clone() }
                                          else { format!("{} — {}", bm.title, bm.url) };
                            let item = gtk::MenuItem::with_label(&display);
                            let url = bm.url.clone();
                            let s2 = s.clone();
                            item.connect_activate(move |_| { s2.with_current_tab(|t| t.load_uri(&url)); });
                            bk_menu.append(&item);
                        }
                    }
                }
                bk_item.set_submenu(Some(&bk_menu));
                menu.append(&bk_item);

                // History submenu
                let hist_item = gtk::MenuItem::with_label("History");
                let hist_menu = gtk::Menu::new();
                {
                    let store = s.history.borrow();
                    if store.entries.is_empty() {
                        let e = gtk::MenuItem::with_label("(no history)");
                        e.set_sensitive(false);
                        hist_menu.append(&e);
                    } else {
                        for entry in store.entries.iter().rev().take(20) {
                            let display = if entry.title.is_empty() { entry.url.clone() }
                                          else { format!("{} — {}", entry.title, entry.url) };
                            let item = gtk::MenuItem::with_label(&display);
                            let url = entry.url.clone();
                            let s2 = s.clone();
                            item.connect_activate(move |_| { s2.with_current_tab(|t| t.load_uri(&url)); });
                            hist_menu.append(&item);
                        }
                    }
                    hist_menu.append(&gtk::SeparatorMenuItem::new());
                    let clear = gtk::MenuItem::with_label("Clear History");
                    let s2 = s.clone();
                    clear.connect_activate(move |_| { s2.history.borrow_mut().clear(); });
                    hist_menu.append(&clear);
                }
                hist_item.set_submenu(Some(&hist_menu));
                menu.append(&hist_item);

                menu.append(&gtk::SeparatorMenuItem::new());

                let private_item = gtk::MenuItem::with_label("New Private Tab");
                let s2 = s.clone();
                private_item.connect_activate(move |_| { s2.add_tab(true); });
                menu.append(&private_item);

                menu.append(&gtk::SeparatorMenuItem::new());

                // Theme submenu
                let theme_item = gtk::MenuItem::with_label("Theme");
                let theme_menu = gtk::Menu::new();
                for theme in Theme::all() {
                    let item = gtk::MenuItem::with_label(theme.display_name());
                    let css_p   = s.css_provider.clone();
                    let d_act   = s.disco_active.clone();
                    let d_ball  = disco_ball_m.clone();
                    let d_ang   = disco_angle_m.clone();
                    let d_ph    = disco_phase_m.clone();
                    let d_br    = disco_ball_run_m.clone();
                    let d_cr    = disco_css_run_m.clone();
                    item.connect_activate(move |_| {
                        match theme {
                            Theme::Disco => {
                                *d_act.borrow_mut() = true;
                                d_ball.show();
                                start_disco_timers(&css_p, &d_ball, &d_act, &d_ang, &d_ph, &d_br, &d_cr);
                            }
                            _ => {
                                *d_act.borrow_mut() = false;
                                d_ball.hide();
                                css_p.load_from_data(theme.css().as_bytes()).ok();
                            }
                        }
                        theme.save();
                    });
                    theme_menu.append(&item);
                }
                theme_item.set_submenu(Some(&theme_menu));
                menu.append(&theme_item);

                menu.show_all();
                menu.popup_at_widget(btn, gdk::Gravity::SouthWest, gdk::Gravity::NorthWest, None);
            });
        }

        // Tab switch: update chrome + play disco note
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
                if *s.disco_active.borrow() {
                    play_disco_note(page_num as usize);
                }
            });
        }

        // Keyboard shortcuts
        {
            let s = state.clone();
            window.connect_key_press_event(move |_, event| {
                let keyval = event.keyval();
                let ctrl = event.state().contains(gdk::ModifierType::CONTROL_MASK);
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
                                    if tabs.len() <= 1 { return gtk::glib::Propagation::Stop; }
                                    if let Some(removed) = tabs.get(page as usize) {
                                        if let Some(pid) = removed.get_pid() {
                                            s.monitor.borrow_mut().remove_pid(pid);
                                        }
                                    }
                                    if (page as usize) < tabs.len() { tabs.remove(page as usize); }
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
                            s.with_current_tab(|t| t.reload());
                            return gtk::glib::Propagation::Stop;
                        }
                        gdk::keys::constants::d => {
                            if let Some(idx) = s.current_tab_index() {
                                let tabs = s.tabs.borrow();
                                if let Some(tab) = tabs.get(idx) {
                                    if let Some(url) = tab.current_uri() {
                                        let title = tab.current_title().unwrap_or_else(|| url.clone());
                                        drop(tabs);
                                        let mut bookmarks = s.bookmarks.borrow_mut();
                                        if bookmarks.is_bookmarked(&url) { bookmarks.remove(&url); }
                                        else { bookmarks.add(&title, &url, None); }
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

        // Resource monitor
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

        // Initial tab
        state.add_tab(private);
        if let Some(url) = initial_url {
            state.with_current_tab(|tab| tab.load_uri(&url));
        }

        // Start disco if persisted
        if *state.disco_active.borrow() {
            disco_ball.show();
            start_disco_timers(
                &state.css_provider,
                &disco_ball,
                &state.disco_active,
                &disco_angle,
                &disco_phase,
                &disco_ball_running,
                &disco_css_running,
            );
        }

        window.show_all();
    }
}

// ── Disco helpers ─────────────────────────────────────────────────────────────

fn start_disco_timers(
    css: &gtk::CssProvider,
    ball: &gtk::DrawingArea,
    active: &Rc<RefCell<bool>>,
    angle: &Rc<RefCell<f64>>,
    phase: &Rc<RefCell<usize>>,
    ball_running: &Rc<RefCell<bool>>,
    css_running: &Rc<RefCell<bool>>,
) {
    if !*ball_running.borrow() {
        *ball_running.borrow_mut() = true;
        let active = active.clone();
        let angle = angle.clone();
        let ball = ball.clone();
        let running = ball_running.clone();
        gtk::glib::timeout_add_local(std::time::Duration::from_millis(33), move || {
            if !*active.borrow() {
                *running.borrow_mut() = false;
                return gtk::glib::ControlFlow::Break;
            }
            *angle.borrow_mut() += 0.05;
            ball.queue_draw();
            gtk::glib::ControlFlow::Continue
        });
    }

    if !*css_running.borrow() {
        *css_running.borrow_mut() = true;
        let active = active.clone();
        let phase = phase.clone();
        let css = css.clone();
        let running = css_running.clone();
        gtk::glib::timeout_add_local(std::time::Duration::from_millis(350), move || {
            if !*active.borrow() {
                *running.borrow_mut() = false;
                return gtk::glib::ControlFlow::Break;
            }
            let p = {
                let mut p = phase.borrow_mut();
                *p = (*p + 1) % 8;
                *p
            };
            css.load_from_data(generate_disco_css(p).as_bytes()).ok();
            gtk::glib::ControlFlow::Continue
        });
    }
}

fn draw_disco_ball(cr: &cairo::Context, width: f64, height: f64, angle: f64) {
    use std::f64::consts::PI;

    let cx = width / 2.0;
    let cy = height / 2.0;
    let r = width.min(height) / 2.0 - 1.5;

    cr.arc(cx, cy, r, 0.0, 2.0 * PI);
    cr.clip();

    cr.set_source_rgb(0.04, 0.01, 0.12);
    cr.paint().ok();

    let n_rows: i32 = 8;
    let n_cols: i32 = 14;
    let colors: &[(f64, f64, f64)] = &[
        (1.0, 0.0, 0.80),
        (0.0, 1.0, 1.0),
        (1.0, 1.0, 0.0),
        (1.0, 0.4, 0.0),
        (0.6, 0.0, 1.0),
        (0.0, 1.0, 0.45),
        (1.0, 0.0, 0.25),
        (0.0, 0.55, 1.0),
    ];

    for row in 0..n_rows {
        let phi = (row as f64 + 0.5) / n_rows as f64 * PI;
        let sin_phi = phi.sin();
        let cos_phi = phi.cos();

        for col in 0..n_cols {
            let theta = (col as f64 / n_cols as f64) * 2.0 * PI + angle;
            let depth = sin_phi * theta.cos();
            let horiz = sin_phi * theta.sin();
            let vert  = cos_phi;

            if depth < 0.0 { continue; }

            let sx = cx + r * horiz;
            let sy = cy - r * vert;
            let tile = (r / n_rows as f64) * (depth * 0.75 + 0.35).min(1.0);
            let color_idx = ((row * 3 + col) as usize + (angle * 1.8) as usize) % colors.len();
            let (rc, gc, bc) = colors[color_idx];
            let brightness = depth * 0.75 + 0.25;

            cr.set_source_rgb(rc * brightness, gc * brightness, bc * brightness);
            cr.rectangle(sx - tile / 2.0, sy - tile / 2.0, tile, tile);
            cr.fill().ok();
        }
    }

    cr.set_source_rgba(1.0, 1.0, 1.0, 0.75);
    cr.arc(cx - r * 0.32, cy - r * 0.32, r * 0.18, 0.0, 2.0 * PI);
    cr.fill().ok();

    cr.set_source_rgba(1.0, 1.0, 1.0, 0.18);
    cr.arc(cx - r * 0.12, cy - r * 0.10, r * 0.40, 0.0, 2.0 * PI);
    cr.fill().ok();

    cr.set_source_rgba(1.0, 1.0, 1.0, 0.35);
    cr.arc(cx, cy, r, 0.0, 2.0 * PI);
    cr.set_line_width(1.2);
    cr.stroke().ok();

    cr.reset_clip();
}

fn play_disco_note(tab_index: usize) {
    let note_pairs: &[(f64, f64)] = &[
        (261.63, 392.00),
        (293.66, 440.00),
        (329.63, 493.88),
        (349.23, 523.25),
        (392.00, 587.33),
        (440.00, 659.25),
        (493.88, 740.00),
        (523.25, 784.00),
    ];
    let (f1, f2) = note_pairs[tab_index % note_pairs.len()];

    std::thread::spawn(move || {
        use std::io::Write;
        use std::process::{Command, Stdio};
        let wav = generate_disco_wav(f1, f2, 180);
        if let Ok(mut child) = Command::new("aplay")
            .args(["-q", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(&wav);
            }
            let _ = child.wait();
        }
    });
}

fn generate_disco_wav(freq1: f64, freq2: f64, duration_ms: u64) -> Vec<u8> {
    let sample_rate: u32 = 22050;
    let num_samples = (sample_rate as u64 * duration_ms / 1000) as usize;
    let mut samples: Vec<u8> = Vec::with_capacity(num_samples * 2);

    for i in 0..num_samples {
        let t = i as f64 / sample_rate as f64;
        let total = duration_ms as f64 / 1000.0;
        let envelope = ((total - t) / total).max(0.0).powf(0.4);
        let s1 = (2.0 * std::f64::consts::PI * freq1 * t).sin();
        let s2 = (2.0 * std::f64::consts::PI * freq2 * t).sin();
        let sample = (11000.0 * envelope * (s1 + s2)) as i16;
        samples.extend_from_slice(&sample.to_le_bytes());
    }

    let data_size = samples.len() as u32;
    let mut wav: Vec<u8> = Vec::with_capacity(44 + samples.len());
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_size).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_size.to_le_bytes());
    wav.extend_from_slice(&samples);
    wav
}
