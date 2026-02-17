use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub title: String,
    pub url: String,
    pub visited: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct HistoryStore {
    pub entries: Vec<HistoryEntry>,
    #[serde(skip)]
    path: PathBuf,
}

const MAX_HISTORY: usize = 10_000;

impl HistoryStore {
    pub fn load() -> Self {
        let path = Self::storage_path();
        if let Ok(data) = fs::read_to_string(&path) {
            if let Ok(mut store) = serde_json::from_str::<HistoryStore>(&data) {
                store.path = path;
                return store;
            }
        }
        HistoryStore {
            entries: Vec::new(),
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

    pub fn record(&mut self, title: &str, url: &str) {
        self.entries.push(HistoryEntry {
            title: title.to_string(),
            url: url.to_string(),
            visited: chrono::Utc::now().to_rfc3339(),
        });
        if self.entries.len() > MAX_HISTORY {
            let drain = self.entries.len() - MAX_HISTORY;
            self.entries.drain(..drain);
        }
        self.save();
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.save();
    }

    pub fn search(&self, query: &str) -> Vec<&HistoryEntry> {
        let q = query.to_lowercase();
        self.entries
            .iter()
            .rev()
            .filter(|e| e.title.to_lowercase().contains(&q) || e.url.to_lowercase().contains(&q))
            .collect()
    }

    fn storage_path() -> PathBuf {
        let mut path = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
        path.push("fuji");
        path.push("history.json");
        path
    }
}
