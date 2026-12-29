use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use lofty::config::WriteOptions;
use lofty::picture::{MimeType, Picture, PictureType};
use lofty::prelude::{Accessor, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::{Tag, TagExt};
use serde::{Deserialize, Serialize};

use crate::core::models::Track;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadedTrack {
    pub track: Track,
    pub file_path: String,
    pub codec: String,
    pub size_bytes: u64,
    pub downloaded_at: u64,
}

pub struct DownloadManager {
    dir: PathBuf,
    index_path: PathBuf,
    items: Mutex<Vec<DownloadedTrack>>,
}

impl DownloadManager {
    pub fn load(dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&dir);
        let index_path = dir.join("downloads.json");
        let loaded: Vec<DownloadedTrack> = fs::read_to_string(&index_path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Vec<DownloadedTrack>>(&raw).ok())
            .unwrap_or_default()
            .into_iter()
            .filter(|entry| Path::new(&entry.file_path).exists())
            .collect();

        Self {
            dir,
            index_path,
            items: Mutex::new(loaded),
        }
    }

    pub fn list(&self) -> Vec<DownloadedTrack> {
        self.items
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn get_file_path(&self, track_id: &str) -> Option<(PathBuf, String)> {
        let entry = self
            .items
            .lock()
            .ok()?
            .iter()
            .find(|e| e.track.id == track_id)
            .cloned()?;
        let path = PathBuf::from(&entry.file_path);
        if path.exists() {
            Some((path, entry.codec))
        } else {
            None
        }
    }

    pub fn get_bytes(&self, track_id: &str) -> Option<(Vec<u8>, String)> {
        let entry = self
            .items
            .lock()
            .ok()?
            .iter()
            .find(|e| e.track.id == track_id)
            .cloned()?;
        let bytes = fs::read(&entry.file_path).ok()?;
        Some((bytes, entry.codec))
    }

    pub fn save(
        &self,
        track: Track,
        bytes: &[u8],
        codec: &str,
        cover_bytes: Option<&[u8]>,
    ) -> Result<DownloadedTrack, String> {
        fs::create_dir_all(&self.dir)
            .map_err(|e| format!("Не удалось создать папку загрузок: {e}"))?;

        let ext = codec_to_ext(codec);
        let safe_id: String = track
            .id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        let file_path = self.dir.join(format!("{safe_id}.{ext}"));
        fs::write(&file_path, bytes).map_err(|e| format!("Ошибка записи файла: {e}"))?;

        // Best-effort metadata & cover embedding (errors don't break download)
        let _ = embed_tags(&file_path, &track, cover_bytes);

        let final_size = fs::metadata(&file_path)
            .map(|m| m.len())
            .unwrap_or(bytes.len() as u64);

        let downloaded_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let entry = DownloadedTrack {
            track,
            file_path: file_path.to_string_lossy().to_string(),
            codec: codec.to_string(),
            size_bytes: final_size,
            downloaded_at,
        };

        let mut guard = self
            .items
            .lock()
            .map_err(|_| "Downloads lock poisoned".to_string())?;
        guard.retain(|item| item.track.id != entry.track.id);
        guard.insert(0, entry.clone());
        self.persist(&guard)?;
        Ok(entry)
    }

    pub fn remove(&self, track_id: &str) -> Result<(), String> {
        let mut guard = self
            .items
            .lock()
            .map_err(|_| "Downloads lock poisoned".to_string())?;
        if let Some(pos) = guard.iter().position(|e| e.track.id == track_id) {
            let removed = guard.remove(pos);
            let _ = fs::remove_file(&removed.file_path);
            self.persist(&guard)?;
        }
        Ok(())
    }

    fn persist(&self, items: &[DownloadedTrack]) -> Result<(), String> {
        let json = serde_json::to_string_pretty(items)
            .map_err(|e| format!("Ошибка сериализации downloads.json: {e}"))?;
        fs::write(&self.index_path, json)
            .map_err(|e| format!("Ошибка записи downloads.json: {e}"))
    }
}

fn embed_tags(path: &Path, track: &Track, cover_bytes: Option<&[u8]>) -> Result<(), String> {
    let mut tagged_file = Probe::open(path)
        .map_err(|e| e.to_string())?
        .read()
        .map_err(|e| e.to_string())?;

    let tag = match tagged_file.primary_tag_mut() {
        Some(primary) => primary,
        None => {
            let tag_type = tagged_file.primary_tag_type();
            tagged_file.insert_tag(Tag::new(tag_type));
            tagged_file
                .primary_tag_mut()
                .ok_or_else(|| "Failed to insert tag".to_string())?
        }
    };

    tag.set_title(track.title.clone());
    let artists: String = track
        .artists
        .iter()
        .map(|a| a.name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    if !artists.is_empty() {
        tag.set_artist(artists);
    }
    if let Some(album) = &track.album {
        tag.set_album(album.title.clone());
        if let Some(year) = album.year {
            tag.set_year(year as u32);
        }
    }
    if let Some(cover) = cover_bytes {
        let pic = Picture::new_unchecked(
            PictureType::CoverFront,
            Some(MimeType::Jpeg),
            None,
            cover.to_vec(),
        );
        tag.push_picture(pic);
    }

    tag.save_to_path(path, WriteOptions::default())
        .map_err(|e| e.to_string())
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
