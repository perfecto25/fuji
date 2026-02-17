use std::fs;
use std::path::PathBuf;

#[derive(Clone, PartialEq)]
pub enum Theme {
    Dark,
    Light,
    Disco,
}

impl Theme {
    pub fn name(&self) -> &str {
        match self {
            Theme::Dark => "dark",
            Theme::Light => "light",
            Theme::Disco => "disco",
        }
    }

    pub fn display_name(&self) -> &str {
        match self {
            Theme::Dark => "Dark",
            Theme::Light => "Light",
            Theme::Disco => "DISCO",
        }
    }

    pub fn from_name(name: &str) -> Self {
        match name {
            "light" => Theme::Light,
            "disco" => Theme::Disco,
            _ => Theme::Dark,
        }
    }

    pub fn css(&self) -> &'static str {
        match self {
            Theme::Dark => DARK_CSS,
            Theme::Light => LIGHT_CSS,
            Theme::Disco => DISCO_CSS,
        }
    }

    fn settings_path() -> Option<PathBuf> {
        dirs::data_local_dir().map(|d| d.join("fuji").join("settings.json"))
    }

    pub fn save(&self) {
        if let Some(path) = Self::settings_path() {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let json = format!("{{\"theme\":\"{}\"}}", self.name());
            let _ = fs::write(path, json);
        }
    }

    pub fn load() -> Self {
        if let Some(path) = Self::settings_path() {
            if let Ok(data) = fs::read_to_string(&path) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&data) {
                    if let Some(name) = v["theme"].as_str() {
                        return Self::from_name(name);
                    }
                }
            }
        }
        Theme::Dark
    }

    pub fn all() -> [Theme; 3] {
        [Theme::Dark, Theme::Light, Theme::Disco]
    }
}

// ── Dark ──────────────────────────────────────────────────────────────────────
const DARK_CSS: &str = r#"
window {
    background-color: #202124;
}

box.navbar {
    background-color: #292a2d;
    border-bottom: 1px solid #1c1c1e;
}

notebook header {
    background-color: #292a2d;
    border: none;
}

notebook tab {
    padding: 6px 14px 8px;
    background-color: transparent;
    color: #9aa0a6;
    border: none;
    min-width: 80px;
    border-radius: 8px 8px 0 0;
    margin-right: 1px;
}

notebook tab:checked {
    background-color: #202124;
    color: #e8eaed;
}

notebook tab label {
    color: inherit;
    font-size: 13px;
}

entry {
    background-color: #303134;
    color: #e8eaed;
    border: 2px solid transparent;
    border-radius: 20px;
    padding: 5px 14px;
    min-height: 28px;
    font-size: 14px;
    box-shadow: none;
}

entry:focus {
    border-color: #8ab4f8;
    background-color: #3c4043;
    box-shadow: none;
}

button {
    background: none;
    background-color: transparent;
    background-image: none;
    color: #9aa0a6;
    border: none;
    border-radius: 50%;
    padding: 6px;
    min-width: 32px;
    min-height: 32px;
    font-size: 16px;
    box-shadow: none;
}

button:hover {
    background-color: rgba(232, 234, 237, 0.10);
    color: #e8eaed;
}

button:active {
    background-color: rgba(232, 234, 237, 0.20);
}

.tab-close {
    min-width: 20px;
    min-height: 20px;
    font-size: 13px;
    padding: 2px 4px;
    border-radius: 50%;
    color: #9aa0a6;
}

.tab-close:hover {
    background-color: rgba(232, 234, 237, 0.20);
    color: #e8eaed;
}

.url-bar-box {
    background-color: #303134;
    border: 2px solid transparent;
    border-radius: 20px;
    padding: 0 2px;
}

.url-bar-box entry {
    background-color: transparent;
    border: none;
    border-radius: 0 20px 20px 0;
    padding: 4px 14px 4px 2px;
    box-shadow: none;
}

.site-info-btn {
    min-width: 32px;
    min-height: 32px;
    border-radius: 20px 0 0 20px;
    border: none;
    padding: 4px 8px;
    font-size: 15px;
    color: #9aa0a6;
}

.site-info-secure {
    color: #81c995;
}

.site-info-insecure {
    color: #f28b82;
}

.site-info-text {
    font-family: monospace;
    font-size: 11px;
    color: #e8eaed;
}

popover {
    background-color: #292a2d;
    color: #e8eaed;
    border: 1px solid #3c3c3e;
    border-radius: 8px;
}

popover label {
    color: #e8eaed;
}

menu {
    background-color: #292a2d;
    color: #e8eaed;
    border: 1px solid #3c3c3e;
    border-radius: 8px;
    padding: 4px;
}

menuitem {
    padding: 6px 14px;
    border-radius: 4px;
}

menuitem:hover {
    background-color: rgba(232, 234, 237, 0.10);
}
"#;

// ── Light ─────────────────────────────────────────────────────────────────────
const LIGHT_CSS: &str = r#"
window {
    background-color: #f1f3f4;
}

box.navbar {
    background-color: #ffffff;
    border-bottom: 1px solid #dadce0;
}

notebook header {
    background-color: #ffffff;
    border: none;
}

notebook tab {
    padding: 6px 14px 8px;
    background-color: transparent;
    color: #5f6368;
    border: none;
    min-width: 80px;
    border-radius: 8px 8px 0 0;
    margin-right: 1px;
}

notebook tab:checked {
    background-color: #f1f3f4;
    color: #202124;
}

notebook tab label {
    color: inherit;
    font-size: 13px;
}

entry {
    background-color: #f1f3f4;
    color: #202124;
    border: 2px solid #dadce0;
    border-radius: 20px;
    padding: 5px 14px;
    min-height: 28px;
    font-size: 14px;
    box-shadow: none;
}

entry:focus {
    border-color: #1a73e8;
    background-color: #ffffff;
    box-shadow: none;
}

button {
    background: none;
    background-color: transparent;
    background-image: none;
    color: #5f6368;
    border: none;
    border-radius: 50%;
    padding: 6px;
    min-width: 32px;
    min-height: 32px;
    font-size: 16px;
    box-shadow: none;
}

button:hover {
    background-color: rgba(60, 64, 67, 0.08);
    color: #202124;
}

button:active {
    background-color: rgba(60, 64, 67, 0.15);
}

.tab-close {
    min-width: 20px;
    min-height: 20px;
    font-size: 13px;
    padding: 2px 4px;
    border-radius: 50%;
    color: #5f6368;
}

.tab-close:hover {
    background-color: rgba(60, 64, 67, 0.15);
    color: #202124;
}

.url-bar-box {
    background-color: #f1f3f4;
    border: 2px solid #dadce0;
    border-radius: 20px;
    padding: 0 2px;
}

.url-bar-box entry {
    background-color: transparent;
    border: none;
    border-radius: 0 20px 20px 0;
    padding: 4px 14px 4px 2px;
    box-shadow: none;
}

.site-info-btn {
    min-width: 32px;
    min-height: 32px;
    border-radius: 20px 0 0 20px;
    border: none;
    padding: 4px 8px;
    font-size: 15px;
    color: #5f6368;
}

.site-info-secure {
    color: #188038;
}

.site-info-insecure {
    color: #c5221f;
}

.site-info-text {
    font-family: monospace;
    font-size: 11px;
    color: #202124;
}

popover {
    background-color: #ffffff;
    color: #202124;
    border: 1px solid #dadce0;
    border-radius: 8px;
}

popover label {
    color: #202124;
}

menu {
    background-color: #ffffff;
    color: #202124;
    border: 1px solid #dadce0;
    border-radius: 8px;
    padding: 4px;
}

menuitem {
    padding: 6px 14px;
    border-radius: 4px;
}

menuitem:hover {
    background-color: rgba(60, 64, 67, 0.08);
}
"#;

// ── DISCO (static initial state) ──────────────────────────────────────────────
const DISCO_CSS: &str = r#"
window {
    background-color: #0d0025;
}

box.navbar {
    background-color: #1a0033;
    border-bottom: 2px solid #ff00ff;
}

notebook header {
    background-color: #1a0033;
    border: none;
}

notebook tab {
    padding: 6px 14px 8px;
    background-color: transparent;
    color: #cc0066;
    border: none;
    min-width: 80px;
    border-radius: 8px 8px 0 0;
    margin-right: 1px;
}

notebook tab:checked {
    background-color: #0d0025;
    color: #ffffff;
}

notebook tab label {
    color: inherit;
    font-size: 13px;
}

entry {
    background-color: #1a0033;
    color: #00ffff;
    border: 2px solid #ff00ff;
    border-radius: 20px;
    padding: 5px 14px;
    min-height: 28px;
    font-size: 14px;
    box-shadow: none;
}

entry:focus {
    border-color: #ffff00;
    background-color: #2a0044;
    box-shadow: none;
}

button {
    background: none;
    background-color: transparent;
    background-image: none;
    color: #ffff00;
    border: none;
    border-radius: 50%;
    padding: 6px;
    min-width: 32px;
    min-height: 32px;
    font-size: 16px;
    box-shadow: none;
}

button:hover {
    background-color: rgba(204, 0, 102, 0.45);
    color: #00ffff;
}

button:active {
    background-color: rgba(204, 0, 102, 0.65);
}

.tab-close {
    min-width: 20px;
    min-height: 20px;
    font-size: 13px;
    padding: 2px 4px;
    border-radius: 50%;
    color: #ffff00;
}

.url-bar-box {
    background-color: #1a0033;
    border: 2px solid #00ffff;
    border-radius: 20px;
    padding: 0 2px;
}

.url-bar-box entry {
    background-color: transparent;
    border: none;
    border-radius: 0 20px 20px 0;
    padding: 4px 14px 4px 2px;
    box-shadow: none;
}

.site-info-btn {
    min-width: 32px;
    min-height: 32px;
    border-radius: 20px 0 0 20px;
    border: none;
    padding: 4px 8px;
    font-size: 15px;
    color: #ffff00;
}

.site-info-secure {
    color: #00ff00;
}

.site-info-insecure {
    color: #ff4444;
}

.site-info-text {
    font-family: monospace;
    font-size: 11px;
    color: #00ffff;
}

popover {
    background-color: #1a0033;
    color: #ffff00;
    border: 2px solid #ff00ff;
    border-radius: 8px;
}

popover label {
    color: #ffff00;
}

menu {
    background-color: #1a0033;
    color: #ffff00;
    border: 2px solid #ff00ff;
    border-radius: 8px;
    padding: 4px;
}

menuitem {
    padding: 6px 14px;
    border-radius: 4px;
}

menuitem:hover {
    background-color: rgba(204, 0, 102, 0.55);
    color: #ffffff;
}
"#;

/// Generate a full DISCO CSS string cycling through 8 wild 80s colour palettes.
/// Keeps the modern structural CSS (border-radius, padding, etc.) intact.
pub fn generate_disco_css(phase: usize) -> String {
    // Each palette: (window_bg, navbar_bg, navbar_border, tab_inactive, tab_active,
    //                entry_border, btn_text, btn_hover_bg, url_border, menu_border)
    let p: &[(&str, &str, &str, &str, &str, &str, &str, &str, &str, &str)] = &[
        ("#0d0025", "#1a0033", "#ff00ff", "#cc0066", "#0d0025", "#ff00ff", "#ffff00", "rgba(204,0,102,0.45)", "#00ffff", "#ff00ff"),
        ("#190030", "#2a0044", "#ff0080", "#ff0080", "#190030", "#ff0080", "#ffffff", "rgba(255,0,128,0.40)", "#ff00ff", "#ff0080"),
        ("#000d33", "#001a55", "#0066ff", "#0066ff", "#000d33", "#00cccc", "#ffff00", "rgba(0,102,255,0.40)", "#00ff88", "#0066ff"),
        ("#1a0000", "#330000", "#ff3300", "#ff3300", "#1a0000", "#ff9900", "#00ffff", "rgba(255,51,0,0.40)",  "#ff00cc", "#ff3300"),
        ("#003300", "#004400", "#00bb44", "#00bb44", "#003300", "#ff6600", "#ff00ff", "rgba(0,187,68,0.40)",  "#ffff00", "#00bb44"),
        ("#1a001a", "#330033", "#9900cc", "#9900cc", "#1a001a", "#ff3399", "#00ffff", "rgba(153,0,204,0.40)", "#66ff00", "#9900cc"),
        ("#001a1a", "#003333", "#009999", "#009999", "#001a1a", "#ff00cc", "#ffff00", "rgba(0,153,153,0.40)", "#ff88ff", "#009999"),
        ("#1a1a00", "#333300", "#bbbb00", "#bbbb00", "#1a1a00", "#ff0066", "#00ffff", "rgba(187,187,0,0.40)", "#ff6600", "#bbbb00"),
    ];
    let (wbg, nbg, nborder, tab_i, tab_a, eborder, btntxt, btnhover, urlborder, mborder) =
        p[phase % p.len()];

    format!(
        r#"
window {{ background-color: {wbg}; }}
box.navbar {{ background-color: {nbg}; border-bottom: 2px solid {nborder}; }}
notebook header {{ background-color: {nbg}; border: none; }}
notebook tab {{ padding: 6px 14px 8px; background-color: transparent; color: {tab_i}; border: none; min-width: 80px; border-radius: 8px 8px 0 0; margin-right: 1px; }}
notebook tab:checked {{ background-color: {tab_a}; color: #ffffff; }}
notebook tab label {{ color: inherit; font-size: 13px; }}
entry {{ background-color: #1a0033; color: #00ffff; border: 2px solid {eborder}; border-radius: 20px; padding: 5px 14px; min-height: 28px; font-size: 14px; box-shadow: none; }}
entry:focus {{ border-color: #ffff00; background-color: #2a0044; box-shadow: none; }}
button {{ background: none; background-color: transparent; background-image: none; color: {btntxt}; border: none; border-radius: 50%; padding: 6px; min-width: 32px; min-height: 32px; font-size: 16px; box-shadow: none; }}
button:hover {{ background-color: {btnhover}; color: #00ffff; }}
button:active {{ background-color: {btnhover}; }}
.tab-close {{ min-width: 20px; min-height: 20px; font-size: 13px; padding: 2px 4px; border-radius: 50%; color: {btntxt}; }}
.url-bar-box {{ background-color: #1a0033; border: 2px solid {urlborder}; border-radius: 20px; padding: 0 2px; }}
.url-bar-box entry {{ background-color: transparent; border: none; border-radius: 0 20px 20px 0; padding: 4px 14px 4px 2px; box-shadow: none; }}
.site-info-btn {{ min-width: 32px; min-height: 32px; border-radius: 20px 0 0 20px; border: none; padding: 4px 8px; font-size: 15px; color: {btntxt}; }}
.site-info-secure {{ color: #00ff00; }}
.site-info-insecure {{ color: #ff4444; }}
.site-info-text {{ font-family: monospace; font-size: 11px; color: #00ffff; }}
popover {{ background-color: #1a0033; color: {btntxt}; border: 2px solid {mborder}; border-radius: 8px; }}
popover label {{ color: {btntxt}; }}
menu {{ background-color: #1a0033; color: {btntxt}; border: 2px solid {mborder}; border-radius: 8px; padding: 4px; }}
menuitem {{ padding: 6px 14px; border-radius: 4px; }}
menuitem:hover {{ background-color: {btnhover}; color: #ffffff; }}
"#
    )
}
