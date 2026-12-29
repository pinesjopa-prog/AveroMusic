use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

pub struct AuthStore {
    path: PathBuf,
    tokens: Mutex<HashMap<String, String>>,
}

impl AuthStore {
    pub fn load(path: PathBuf) -> Self {
        let tokens = fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<HashMap<String, String>>(&raw).ok())
            .unwrap_or_default();

        Self {
            path,
            tokens: Mutex::new(tokens),
        }
    }

    pub fn get_token(&self, provider_id: &str) -> Option<String> {
        self.tokens
            .lock()
            .ok()
            .and_then(|map| map.get(provider_id).cloned())
    }

    pub fn set_token(&self, provider_id: &str, token: String) -> Result<(), String> {
        let mut guard = self
            .tokens
            .lock()
            .map_err(|_| "Auth lock poisoned".to_string())?;
        guard.insert(provider_id.to_string(), token);
        self.persist(&guard)
    }

    pub fn remove_token(&self, provider_id: &str) -> Result<(), String> {
        let mut guard = self
            .tokens
            .lock()
            .map_err(|_| "Auth lock poisoned".to_string())?;
        guard.remove(provider_id);
        self.persist(&guard)
    }

    fn persist(&self, map: &HashMap<String, String>) -> Result<(), String> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Failed to create auth dir: {e}"))?;
        }
        let json = serde_json::to_string_pretty(map)
            .map_err(|e| format!("Failed to serialize auth store: {e}"))?;
        fs::write(&self.path, json).map_err(|e| format!("Failed to write auth store: {e}"))
    }
}
