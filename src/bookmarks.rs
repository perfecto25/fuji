use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bookmark {
    pub title: String,
    pub url: String,
    pub folder: Option<String>,
    pub added: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct BookmarkStore {
    pub bookmarks: Vec<Bookmark>,
    #[serde(skip)]
    path: PathBuf,
}

impl BookmarkStore {
    pub fn load() -> Self {
        let path = Self::storage_path();
        if let Ok(data) = fs::read_to_string(&path) {
            if let Ok(mut store) = serde_json::from_str::<BookmarkStore>(&data) {
                store.path = path;
                return store;
            }
        }
        BookmarkStore {
            bookmarks: Vec::new(),
            path,
        }
    }

    pub fn save(&self) {
        if let Some(parent) = self.path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(&self.path, json);
        }
    }

    pub fn add(&mut self, title: &str, url: &str, folder: Option<&str>) {
        if self.bookmarks.iter().any(|b| b.url == url) {
            return;
        }
        self.bookmarks.push(Bookmark {
            title: title.to_string(),
            url: url.to_string(),
            folder: folder.map(String::from),
            added: chrono::Utc::now().to_rfc3339(),
        });
        self.save();
    }

    pub fn remove(&mut self, url: &str) {
        self.bookmarks.retain(|b| b.url != url);
        self.save();
    }

    pub fn is_bookmarked(&self, url: &str) -> bool {
        self.bookmarks.iter().any(|b| b.url == url)
    }

    pub fn list(&self) -> &[Bookmark] {
        &self.bookmarks
    }

    fn storage_path() -> PathBuf {
        let mut path = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
        path.push("fuji");
        path.push("bookmarks.json");
        path
    }
}
