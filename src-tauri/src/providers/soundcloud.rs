use async_trait::async_trait;
use serde_json::Value;
use tokio::sync::RwLock;

use crate::core::models::{
    Artist, AudioQuality, ContentKind, Lyrics, Playlist, ProviderCapabilities, ProviderError,
    SearchResult, StreamSource, Track,
};
use crate::core::provider::MusicProvider;

pub struct SoundcloudProvider {
    http: reqwest::Client,
    client_id: RwLock<Option<String>>,
}

impl Default for SoundcloudProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl SoundcloudProvider {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
            .build()
            .unwrap_or_default();
        Self {
            http,
            client_id: RwLock::new(None),
        }
    }

    fn extract_script_urls(html: &str) -> Vec<String> {
        let mut urls = Vec::new();
        let needle = "https://a-v2.sndcdn.com/assets/";
        let mut start = 0;
        while let Some(pos) = html[start..].find(needle) {
            let abs = start + pos;
            let rest = &html[abs..];
            if let Some(end) = rest.find('"').or_else(|| rest.find('\'')) {
                let candidate = &rest[..end];
                if candidate.ends_with(".js") && !urls.contains(&candidate.to_string()) {
                    urls.push(candidate.to_string());
                }
                start = abs + end;
            } else {
                break;
            }
        }
        urls
    }

    fn extract_client_id(js: &str) -> Option<String> {
        for pat in ["client_id:\"", "client_id='", "client_id="] {
            if let Some(pos) = js.find(pat) {
                let rest = &js[pos + pat.len()..];
                let token: String = rest
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric())
                    .collect();
                if token.len() >= 20 {
                    return Some(token);
                }
            }
        }
        None
    }

    async fn fetch_fresh_client_id(&self) -> Result<String, ProviderError> {
        let html = self
            .http
            .get("https://soundcloud.com")
            .send()
            .await
            .map_err(|e| ProviderError::Network(format!("SoundCloud error: {e}")))?
            .text()
            .await
            .map_err(|e| ProviderError::Network(format!("SoundCloud read error: {e}")))?;

        let scripts = Self::extract_script_urls(&html);
        for url in scripts.iter().rev().take(6) {
            let Ok(resp) = self.http.get(url).send().await else {
                continue;
            };
            let Ok(js) = resp.text().await else {
                continue;
            };
            if let Some(cid) = Self::extract_client_id(&js) {
                *self.client_id.write().await = Some(cid.clone());
                return Ok(cid);
            }
        }

        Err(ProviderError::Api(
            "Не удалось получить client_id SoundCloud".into(),
        ))
    }

    async fn get_client_id(&self, force_refresh: bool) -> Result<String, ProviderError> {
        if !force_refresh {
            if let Some(cid) = self.client_id.read().await.clone() {
                return Ok(cid);
            }
        }
        self.fetch_fresh_client_id().await
    }
}

#[async_trait]
impl MusicProvider for SoundcloudProvider {
    fn id(&self) -> &'static str {
        "soundcloud"
    }

    fn name(&self) -> &'static str {
        "SoundCloud"
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            wave: false,
            lossless: false,
            lyrics: false,
            downloads: true,
            likes: true,
        }
    }

    fn is_authenticated(&self) -> bool {
        true
    }

    async fn search(&self, query: &str) -> Result<SearchResult, ProviderError> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok(SearchResult::default());
        }

        let mut last_status = None;
        for attempt in 0..2 {
            let cid = self.get_client_id(attempt > 0).await?;
            let resp = self
                .http
                .get("https://api-v2.soundcloud.com/search/tracks")
                .query(&[("q", trimmed), ("client_id", &cid), ("limit", "25")])
                .send()
                .await
                .map_err(|e| ProviderError::Network(format!("SoundCloud search error: {e}")))?;

            let status = resp.status();
            if status.as_u16() == 401 || status.as_u16() == 403 {
                last_status = Some(status);
                continue;
            }
            if !status.is_success() {
                return Err(ProviderError::Api(format!(
                    "SoundCloud search HTTP {status}"
                )));
            }

            let data: Value = resp
                .json()
                .await
                .map_err(|e| ProviderError::Api(format!("SoundCloud JSON error: {e}")))?;

            let mut tracks = Vec::new();
            if let Some(items) = data["collection"].as_array() {
                for item in items {
                    let Some(id_num) = item["id"].as_u64() else {
                        continue;
                    };
                    let title = item["title"].as_str().unwrap_or("").trim().to_string();
                    if title.is_empty() {
                        continue;
                    }
                    let artist_name = item["user"]["username"]
                        .as_str()
                        .unwrap_or("SoundCloud")
                        .trim()
                        .to_string();
                    let duration_ms = item["duration"].as_u64().unwrap_or(0);
                    let cover_url = item["artwork_url"]
                        .as_str()
                        .map(|u| u.replace("-large", "-t500x500"))
                        .or_else(|| item["user"]["avatar_url"].as_str().map(|s| s.to_string()));

                    tracks.push(Track {
                        id: format!("sc:{id_num}"),
                        provider_id: "soundcloud".to_string(),
                        title,
                        artists: vec![Artist {
                            id: format!("sc-user:{}", item["user"]["id"].as_u64().unwrap_or(0)),
                            provider_id: "soundcloud".to_string(),
                            name: artist_name,
                            cover_url: None,
                        }],
                        album: None,
                        duration_ms,
                        cover_url,
                        content_kind: ContentKind::Music,
                        liked: false,
                        available_qualities: vec![AudioQuality::High],
                    });
                }
            }

            return Ok(SearchResult {
                tracks,
                albums: Vec::new(),
                artists: Vec::new(),
                playlists: Vec::new(),
            });
        }

        Err(ProviderError::Api(format!(
            "SoundCloud auth error: {:?}",
            last_status
        )))
    }

    async fn get_liked_tracks(&self) -> Result<Vec<Track>, ProviderError> {
        Err(ProviderError::NotSupported)
    }

    async fn get_playlists(&self) -> Result<Vec<Playlist>, ProviderError> {
        Err(ProviderError::NotSupported)
    }

    async fn get_track_stream(
        &self,
        track_id: &str,
        _quality: AudioQuality,
    ) -> Result<StreamSource, ProviderError> {
        let sc_id = track_id.strip_prefix("sc:").unwrap_or(track_id);
        let mut last_status = None;
        for attempt in 0..2 {
            let cid = self.get_client_id(attempt > 0).await?;
            let info_url = format!("https://api-v2.soundcloud.com/tracks/{sc_id}?client_id={cid}");

            let resp = self
                .http
                .get(&info_url)
                .send()
                .await
                .map_err(|e| ProviderError::Network(format!("SoundCloud track error: {e}")))?;
            let status = resp.status();
            if status.as_u16() == 401 || status.as_u16() == 403 {
                last_status = Some(status);
                continue;
            }
            if !status.is_success() {
                return Err(ProviderError::Api(format!(
                    "SoundCloud track HTTP {status}"
                )));
            }

            let data: Value = resp
                .json()
                .await
                .map_err(|e| ProviderError::Api(format!("SoundCloud JSON error: {e}")))?;

            let transcodings = data["media"]["transcodings"]
                .as_array()
                .ok_or_else(|| ProviderError::Api("Нет потоков SoundCloud для трека".into()))?;

            let chosen = transcodings
                .iter()
                .find(|t| {
                    t["format"]["protocol"].as_str() == Some("progressive")
                        && t["format"]["mime_type"]
                            .as_str()
                            .unwrap_or("")
                            .contains("mpeg")
                })
                .or_else(|| {
                    transcodings.iter().find(|t| {
                        t["format"]["protocol"].as_str() == Some("hls")
                            && t["format"]["mime_type"]
                                .as_str()
                                .unwrap_or("")
                                .contains("mpeg")
                    })
                })
                .or_else(|| {
                    transcodings
                        .iter()
                        .find(|t| t["format"]["protocol"].as_str() == Some("progressive"))
                })
                .or_else(|| {
                    transcodings
                        .iter()
                        .find(|t| t["format"]["protocol"].as_str() == Some("hls"))
                })
                .ok_or_else(|| {
                    ProviderError::Api("Не найден аудиопоток SoundCloud".into())
                })?;

            let is_hls = chosen["format"]["protocol"].as_str() == Some("hls");
            let tc_url = chosen["url"]
                .as_str()
                .ok_or_else(|| ProviderError::Api("Пустой URL транскодинга SoundCloud".into()))?;

            let sep = if tc_url.contains('?') { '&' } else { '?' };
            let stream_info: Value = self
                .http
                .get(format!("{tc_url}{sep}client_id={cid}"))
                .send()
                .await
                .map_err(|e| ProviderError::Network(format!("SoundCloud stream error: {e}")))?
                .json()
                .await
                .map_err(|e| ProviderError::Api(format!("SoundCloud stream JSON error: {e}")))?;

            let url = stream_info["url"]
                .as_str()
                .ok_or_else(|| {
                    ProviderError::Api("Не удалось получить URL аудио SoundCloud".into())
                })?
                .to_string();

            return Ok(StreamSource {
                url,
                quality: AudioQuality::High,
                codec: if is_hls {
                    "mp3-hls".to_string()
                } else {
                    "mp3".to_string()
                },
                bitrate_kbps: Some(128),
            });
        }

        Err(ProviderError::Api(format!(
            "SoundCloud auth error: {:?}",
            last_status
        )))
    }

    async fn get_lyrics(&self, _track_id: &str) -> Result<Option<Lyrics>, ProviderError> {
        Ok(None)
    }
}
