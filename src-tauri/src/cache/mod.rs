use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheEntry {
    pub track_id: String,
    pub file_path: String,
    pub codec: String,
    pub size_bytes: u64,
    pub last_accessed: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheStats {
    pub count: usize,
    pub size_bytes: u64,
    pub limit_mb: u64,
}

pub struct CacheManager {
    dir: PathBuf,
    index_path: PathBuf,
    entries: Mutex<Vec<CacheEntry>>,
}

impl CacheManager {
    pub fn load(dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&dir);
        let index_path = dir.join("cache.json");
        let entries: Vec<CacheEntry> = fs::read_to_string(&index_path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Vec<CacheEntry>>(&raw).ok())
            .unwrap_or_default()
            .into_iter()
            .filter(|e| Path::new(&e.file_path).exists())
            .collect();

        Self {
            dir,
            index_path,
            entries: Mutex::new(entries),
        }
    }

    pub fn get_file_path(&self, track_id: &str) -> Option<(PathBuf, String)> {
        let mut guard = self.entries.lock().ok()?;
        let pos = guard.iter().position(|e| e.track_id == track_id)?;
        let path = PathBuf::from(&guard[pos].file_path);
        if !path.exists() {
            guard.remove(pos);
            let _ = self.persist(&guard);
            return None;
        }
        let codec = guard[pos].codec.clone();
        guard[pos].last_accessed = now_secs();
        let _ = self.persist(&guard);
        Some((path, codec))
    }

    pub fn put_stream_path(&self, track_id: &str, codec: &str) -> PathBuf {
        let _ = fs::create_dir_all(&self.dir);
        let ext = codec_to_ext(codec);
        let safe_id: String = track_id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        self.dir.join(format!("{safe_id}.{ext}"))
    }

    pub fn register_file(&self, track_id: &str, file_path: PathBuf, codec: &str, limit_mb: u64) {
        if limit_mb == 0 {
            return;
        }
        let size_bytes = fs::metadata(&file_path).map(|m| m.len()).unwrap_or(0);
        let Ok(mut guard) = self.entries.lock() else {
            return;
        };
        guard.retain(|e| e.track_id != track_id);
        guard.push(CacheEntry {
            track_id: track_id.to_string(),
            file_path: file_path.to_string_lossy().to_string(),
            codec: codec.to_string(),
            size_bytes,
            last_accessed: now_secs(),
        });

        let limit_bytes = limit_mb.saturating_mul(1024 * 1024);
        let mut total: u64 = guard.iter().map(|e| e.size_bytes).sum();
        if total > limit_bytes {
            guard.sort_by_key(|e| e.last_accessed);
            while total > limit_bytes && !guard.is_empty() {
                let oldest = guard.remove(0);
                total = total.saturating_sub(oldest.size_bytes);
                let _ = fs::remove_file(&oldest.file_path);
            }
        }
        let _ = self.persist(&guard);
    }

    pub fn get_bytes(&self, track_id: &str) -> Option<(Vec<u8>, String)> {
        let mut guard = self.entries.lock().ok()?;
        let pos = guard.iter().position(|e| e.track_id == track_id)?;
        let path = guard[pos].file_path.clone();
        let codec = guard[pos].codec.clone();
        let bytes = fs::read(&path).ok()?;
        guard[pos].last_accessed = now_secs();
        let _ = self.persist(&guard);
        Some((bytes, codec))
    }

    pub fn put(&self, track_id: &str, bytes: &[u8], codec: &str, limit_mb: u64) {
        if limit_mb == 0 {
            return;
        }
        let _ = fs::create_dir_all(&self.dir);
        let ext = codec_to_ext(codec);
        let safe_id: String = track_id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        let file_path = self.dir.join(format!("{safe_id}.{ext}"));
        if fs::write(&file_path, bytes).is_err() {
            return;
        }

        let Ok(mut guard) = self.entries.lock() else {
            return;
        };
        guard.retain(|e| e.track_id != track_id);
        guard.push(CacheEntry {
            track_id: track_id.to_string(),
            file_path: file_path.to_string_lossy().to_string(),
            codec: codec.to_string(),
            size_bytes: bytes.len() as u64,
            last_accessed: now_secs(),
        });

        let limit_bytes = limit_mb.saturating_mul(1024 * 1024);
        let mut total: u64 = guard.iter().map(|e| e.size_bytes).sum();
        if total > limit_bytes {
            guard.sort_by_key(|e| e.last_accessed);
            while total > limit_bytes && !guard.is_empty() {
                let oldest = guard.remove(0);
                total = total.saturating_sub(oldest.size_bytes);
                let _ = fs::remove_file(&oldest.file_path);
            }
        }

        let _ = self.persist(&guard);
    }

    pub fn stats(&self, limit_mb: u64) -> CacheStats {
        let guard = self.entries.lock().ok();
        let (count, size_bytes) = guard
            .map(|g| (g.len(), g.iter().map(|e| e.size_bytes).sum()))
            .unwrap_or((0, 0));
        CacheStats {
            count,
            size_bytes,
            limit_mb,
        }
    }

    pub fn clear(&self) -> Result<(), String> {
        let mut guard = self
            .entries
            .lock()
            .map_err(|_| "Cache lock poisoned".to_string())?;
        for entry in guard.drain(..) {
            let _ = fs::remove_file(&entry.file_path);
        }
        self.persist(&guard)
    }

    fn persist(&self, entries: &[CacheEntry]) -> Result<(), String> {
        let json = serde_json::to_string_pretty(entries)
            .map_err(|e| format!("Ошибка сериализации cache.json: {e}"))?;
        fs::write(&self.index_path, json)
            .map_err(|e| format!("Ошибка записи cache.json: {e}"))
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn codec_to_ext(codec: &str) -> &'static str {
    let lower = codec.to_lowercase();
    if lower.contains("flac") {
        "flac"
    } else if lower.contains("aac") || lower.contains("mp4") {
        "m4a"
    } else if lower.contains("ogg") {
        "ogg"
    } else {
        "mp3"
    }
}
