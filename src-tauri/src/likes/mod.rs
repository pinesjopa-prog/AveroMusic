use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use crate::core::models::Track;

pub struct ExternalLikesStore {
    path: PathBuf,
    items: Mutex<Vec<Track>>,
}

impl ExternalLikesStore {
    pub fn load(path: PathBuf) -> Self {
        let loaded = fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Vec<Track>>(&raw).ok())
            .unwrap_or_default();
        Self {
            path,
            items: Mutex::new(loaded),
        }
    }

    pub fn list(&self) -> Vec<Track> {
        self.items.lock().map(|g| g.clone()).unwrap_or_default()
    }

    pub fn toggle(&self, mut track: Track, liked: bool) -> Result<(), String> {
        let snapshot = {
            let mut guard = self
                .items
                .lock()
                .map_err(|_| "ExternalLikesStore lock poisoned".to_string())?;
            guard.retain(|t| t.id != track.id);
            if liked {
                track.liked = true;
                guard.insert(0, track);
            }
            guard.clone()
        };

        if let Some(parent) = self.path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let json = serde_json::to_string_pretty(&snapshot)
            .map_err(|e| format!("Ошибка сериализации лайков: {e}"))?;
        fs::write(&self.path, json)
            .map_err(|e| format!("Ошибка записи external_likes.json: {e}"))
    }
}
