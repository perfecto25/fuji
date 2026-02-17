use gtk::prelude::*;
use webkit2gtk::WebViewExt;
use std::cell::Cell;
use std::rc::Rc;

pub struct Tab {
    pub webview: webkit2gtk::WebView,
    pub label: gtk::Label,
    pub container: gtk::Box,
    pub close_button: gtk::Button,
    pub is_private: bool,
    pid: Rc<Cell<Option<u32>>>,
}

impl Tab {
    pub fn new(private: bool) -> Self {
        let webview = if private {
            let data_manager = webkit2gtk::WebsiteDataManager::new_ephemeral();
            let context = webkit2gtk::WebContext::builder()
                .website_data_manager(&data_manager)
                .build();
            webkit2gtk::WebView::with_context(&context)
        } else {
            webkit2gtk::WebView::new()
        };

        if let Some(settings) = WebViewExt::settings(&webview) {
            use webkit2gtk::SettingsExt;
            settings.set_enable_javascript(true);
            settings.set_enable_smooth_scrolling(true);
            settings.set_hardware_acceleration_policy(
                webkit2gtk::HardwareAccelerationPolicy::Always,
            );
            settings.set_enable_back_forward_navigation_gestures(true);
        }

        let label = gtk::Label::new(Some("New Tab"));
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        label.set_width_chars(18);
        label.set_max_width_chars(30);
        label.set_xalign(0.0);

        let close_button = gtk::Button::with_label("\u{00d7}");
        close_button.set_relief(gtk::ReliefStyle::None);
        close_button.style_context().add_class("tab-close");

        let container = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        container.add_events(gdk::EventMask::BUTTON_PRESS_MASK);
        if private {
            let icon = gtk::Label::new(Some("[P]"));
            container.pack_start(&icon, false, false, 0);
        }
        container.pack_start(&label, true, true, 0);
        container.pack_end(&close_button, false, false, 0);
        container.show_all();

        // Update tab title when the page title changes
        let tab_label = label.clone();
        webview.connect_title_notify(move |wv| {
            if let Some(title) = wv.title() {
                let title_str = title.to_string();
                if !title_str.is_empty() {
                    tab_label.set_text(&title_str);
                    tab_label.set_tooltip_text(Some(&title_str));
                }
            }
        });

        // Also update on URI change (catches pages that set title late or not at all)
        let tab_label2 = label.clone();
        WebViewExt::connect_uri_notify(&webview, move |wv| {
            // If there's no title yet, show a cleaned-up version of the URI
            if wv.title().map(|t| t.to_string()).unwrap_or_default().is_empty() {
                if let Some(uri) = wv.uri() {
                    let uri_str = uri.to_string();
                    let display = uri_str
                        .strip_prefix("https://")
                        .or_else(|| uri_str.strip_prefix("http://"))
                        .unwrap_or(&uri_str);
                    let display = display.strip_prefix("www.").unwrap_or(display);
                    if !display.is_empty() && display != "blank" {
                        tab_label2.set_text(display);
                        tab_label2.set_tooltip_text(Some(&uri_str));
                    }
                }
            }
        });

        Tab {
            webview,
            label,
            container,
            close_button,
            is_private: private,
            pid: Rc::new(Cell::new(None)),
        }
    }

    pub fn load_uri(&self, uri: &str) {
        let uri = if !uri.contains("://") {
            if uri.contains('.') && !uri.contains(' ') {
                format!("https://{}", uri)
            } else {
                format!(
                    "https://duckduckgo.com/?q={}",
                    url::form_urlencoded::byte_serialize(uri.as_bytes()).collect::<String>()
                )
            }
        } else {
            uri.to_string()
        };
        self.webview.load_uri(&uri);
    }

    pub fn go_back(&self) {
        if self.webview.can_go_back() {
            self.webview.go_back();
        }
    }

    pub fn go_forward(&self) {
        if self.webview.can_go_forward() {
            self.webview.go_forward();
        }
    }

    pub fn reload(&self) {
        self.webview.reload();
    }

    pub fn stop(&self) {
        self.webview.stop_loading();
    }

    pub fn current_uri(&self) -> Option<String> {
        self.webview.uri().map(|s| s.to_string())
    }

    pub fn current_title(&self) -> Option<String> {
        self.webview.title().map(|s| s.to_string())
    }

    pub fn set_pid(&self, pid: u32) {
        self.pid.set(Some(pid));
    }

    pub fn get_pid(&self) -> Option<u32> {
        self.pid.get()
    }
}
