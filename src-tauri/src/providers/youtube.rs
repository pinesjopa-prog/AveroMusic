use async_trait::async_trait;
use serde_json::{json, Value};

use crate::core::models::{
    Artist, AudioQuality, ContentKind, Lyrics, Playlist, ProviderCapabilities, ProviderError,
    SearchResult, StreamSource, Track,
};
use crate::core::provider::MusicProvider;

pub struct YoutubeProvider {
    http: reqwest::Client,
}

impl Default for YoutubeProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl YoutubeProvider {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
            .build()
            .unwrap_or_default();
        Self { http }
    }

    fn parse_duration_ms(text: &str) -> u64 {
        let parts: Vec<u64> = text
            .trim()
            .split(':')
            .filter_map(|p| p.trim().parse::<u64>().ok())
            .collect();
        match parts.as_slice() {
            [m, s] => (m * 60 + s) * 1000,
            [h, m, s] => (h * 3600 + m * 60 + s) * 1000,
            _ => 0,
        }
    }

    fn collect_renderers<'a>(value: &'a Value, key: &str, out: &mut Vec<&'a Value>) {
        match value {
            Value::Object(map) => {
                if let Some(v) = map.get(key) {
                    out.push(v);
                }
                for v in map.values() {
                    Self::collect_renderers(v, key, out);
                }
            }
            Value::Array(arr) => {
                for v in arr {
                    Self::collect_renderers(v, key, out);
                }
            }
            _ => {}
        }
    }

    fn parse_ytmusic_tracks(root: &Value) -> Vec<Track> {
        let mut items = Vec::new();
        Self::collect_renderers(root, "musicResponsiveListItemRenderer", &mut items);

        let mut seen = std::collections::HashSet::new();
        let mut tracks = Vec::new();

        for item in items {
            let video_id = item["playlistItemData"]["videoId"]
                .as_str()
                .or_else(|| {
                    item["overlay"]["musicItemThumbnailOverlayRenderer"]["content"]
                        ["musicPlayButtonRenderer"]["playNavigationEndpoint"]["watchEndpoint"]
                        ["videoId"]
                        .as_str()
                });
            let Some(video_id) = video_id else {
                continue;
            };
            if video_id.is_empty() || !seen.insert(video_id.to_string()) {
                continue;
            }

            let cols = item["flexColumns"].as_array();
            let title = cols
                .and_then(|c| c.first())
                .and_then(|c| {
                    c["musicResponsiveListItemFlexColumnRenderer"]["text"]["runs"]
                        .as_array()
                })
                .and_then(|runs| runs.first())
                .and_then(|r| r["text"].as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            if title.is_empty() {
                continue;
            }

            let mut artist_name = String::new();
            let mut duration_ms = 0u64;

            if let Some(col2_runs) = cols
                .and_then(|c| c.get(1))
                .and_then(|c| {
                    c["musicResponsiveListItemFlexColumnRenderer"]["text"]["runs"]
                        .as_array()
                })
            {
                let mut artist_parts = Vec::new();
                for run in col2_runs {
                    let txt = run["text"].as_str().unwrap_or("").trim();
                    if txt.is_empty() || txt == "•" || txt == "·" || txt == "," {
                        continue;
                    }
                    if txt.contains(':') && txt.chars().all(|c| c.is_ascii_digit() || c == ':') {
                        duration_ms = Self::parse_duration_ms(txt);
                        continue;
                    }
                    if artist_parts.len() < 2
                        && !txt.contains("просм")
                        && !txt.contains("views")
                        && !txt.contains("plays")
                    {
                        artist_parts.push(txt.to_string());
                    }
                }
                artist_name = artist_parts.join(", ");
            }

            if artist_name.is_empty() {
                artist_name = "YouTube Music".to_string();
            }

            let cover_url = item["thumbnail"]["musicThumbnailRenderer"]["thumbnail"]["thumbnails"]
                .as_array()
                .and_then(|arr| arr.last())
                .and_then(|t| t["url"].as_str())
                .map(|s| s.to_string());

            tracks.push(Track {
                id: format!("yt:{video_id}"),
                provider_id: "youtube".to_string(),
                title,
                artists: vec![Artist {
                    id: format!("yt-artist:{video_id}"),
                    provider_id: "youtube".to_string(),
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
            if tracks.len() >= 25 {
                break;
            }
        }

        tracks
    }

    fn parse_web_video_tracks(root: &Value) -> Vec<Track> {
        let mut items = Vec::new();
        Self::collect_renderers(root, "videoRenderer", &mut items);

        let mut seen = std::collections::HashSet::new();
        let mut tracks = Vec::new();

        for item in items {
            let Some(video_id) = item["videoId"].as_str() else {
                continue;
            };
            if video_id.is_empty() || !seen.insert(video_id.to_string()) {
                continue;
            }

            let title = item["title"]["runs"]
                .as_array()
                .and_then(|r| r.first())
                .and_then(|r| r["text"].as_str())
                .or_else(|| item["title"]["simpleText"].as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            if title.is_empty() {
                continue;
            }

            let artist_name = item["ownerText"]["runs"]
                .as_array()
                .and_then(|r| r.first())
                .and_then(|r| r["text"].as_str())
                .unwrap_or("YouTube")
                .trim()
                .to_string();

            let duration_ms = item["lengthText"]["simpleText"]
                .as_str()
                .map(Self::parse_duration_ms)
                .unwrap_or(0);

            let cover_url = item["thumbnail"]["thumbnails"]
                .as_array()
                .and_then(|arr| arr.last())
                .and_then(|t| t["url"].as_str())
                .map(|s| s.to_string());

            tracks.push(Track {
                id: format!("yt:{video_id}"),
                provider_id: "youtube".to_string(),
                title,
                artists: vec![Artist {
                    id: format!("yt-artist:{video_id}"),
                    provider_id: "youtube".to_string(),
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
            if tracks.len() >= 25 {
                break;
            }
        }

        tracks
    }

    async fn fetch_stream_with_client(
        &self,
        video_id: &str,
        client_obj: Value,
        user_agent: &str,
        client_id: &str,
        client_version: &str,
    ) -> Result<StreamSource, ProviderError> {
        let body = json!({
            "context": {
                "client": client_obj
            },
            "videoId": video_id,
            "contentCheckOk": true,
            "racyCheckOk": true
        });

        let resp = self
            .http
            .post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
            .header("User-Agent", user_agent)
            .header("X-YouTube-Client-Name", client_id)
            .header("X-YouTube-Client-Version", client_version)
            .json(&body)
            .send()
            .await
            .map_err(|e| ProviderError::Network(format!("YouTube player error: {e}")))?;

        if !resp.status().is_success() {
            return Err(ProviderError::Api(format!(
                "YouTube player HTTP {}",
                resp.status()
            )));
        }

        let data: Value = resp
            .json()
            .await
            .map_err(|e| ProviderError::Api(format!("YouTube JSON error: {e}")))?;

        let formats = data["streamingData"]["adaptiveFormats"]
            .as_array()
            .ok_or_else(|| ProviderError::Api("Нет доступных аудиопотоков YouTube".into()))?;

        let mut best: Option<(u64, String, Option<u32>)> = None;
        for fmt in formats {
            let mime = fmt["mimeType"].as_str().unwrap_or("");
            if !mime.starts_with("audio/mp4") {
                continue;
            }
            let Some(url) = fmt["url"].as_str() else {
                continue;
            };
            let bitrate = fmt["bitrate"].as_u64().unwrap_or(0);
            if best.as_ref().map(|b| bitrate > b.0).unwrap_or(true) {
                best = Some((bitrate, url.to_string(), Some((bitrate / 1000) as u32)));
            }
        }

        let (_, url, bitrate_kbps) = best.ok_or_else(|| {
            ProviderError::Api("Не удалось получить прямой audio/mp4 поток YouTube".into())
        })?;

        Ok(StreamSource {
            url,
            quality: AudioQuality::High,
            codec: "m4a".to_string(),
            bitrate_kbps,
        })
    }
}

#[async_trait]
impl MusicProvider for YoutubeProvider {
    fn id(&self) -> &'static str {
        "youtube"
    }

    fn name(&self) -> &'static str {
        "YouTube Music"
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

        let ytm_body = json!({
            "context": {
                "client": {
                    "clientName": "WEB_REMIX",
                    "clientVersion": "1.20241120.01.00",
                    "hl": "ru",
                    "gl": "RU"
                }
            },
            "query": trimmed,
            "params": "EgWKAQIIAWoKEAkQBRAKEAMQBA%3D%3D"
        });

        let mut tracks = Vec::new();
        if let Ok(resp) = self
            .http
            .post("https://music.youtube.com/youtubei/v1/search?prettyPrint=false")
            .header("Origin", "https://music.youtube.com")
            .header("Referer", "https://music.youtube.com/")
            .json(&ytm_body)
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(data) = resp.json::<Value>().await {
                    tracks = Self::parse_ytmusic_tracks(&data);
                }
            }
        }

        if tracks.is_empty() {
            let web_body = json!({
                "context": {
                    "client": {
                        "clientName": "WEB",
                        "clientVersion": "2.20241120.01.00",
                        "hl": "ru",
                        "gl": "RU"
                    }
                },
                "query": trimmed
            });
            let resp = self
                .http
                .post("https://www.youtube.com/youtubei/v1/search?prettyPrint=false")
                .json(&web_body)
                .send()
                .await
                .map_err(|e| ProviderError::Network(format!("YouTube search error: {e}")))?;
            if !resp.status().is_success() {
                return Err(ProviderError::Api(format!(
                    "YouTube search HTTP {}",
                    resp.status()
                )));
            }
            let data: Value = resp
                .json()
                .await
                .map_err(|e| ProviderError::Api(format!("YouTube JSON error: {e}")))?;
            tracks = Self::parse_web_video_tracks(&data);
        }

        Ok(SearchResult {
            tracks,
            albums: Vec::new(),
            artists: Vec::new(),
            playlists: Vec::new(),
        })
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
        let video_id = track_id.strip_prefix("yt:").unwrap_or(track_id);

        let android_vr = json!({
            "clientName": "ANDROID_VR",
            "clientVersion": "1.61.48",
            "deviceMake": "Oculus",
            "deviceModel": "Quest 3",
            "androidSdkVersion": 32,
            "osName": "Android",
            "osVersion": "12L",
            "hl": "ru",
            "gl": "RU"
        });
        let vr_ua = "com.google.android.apps.youtube.vr.oculus/1.61.48 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip";
        if let Ok(stream) = self
            .fetch_stream_with_client(video_id, android_vr, vr_ua, "28", "1.61.48")
            .await
        {
            return Ok(stream);
        }

        let ios = json!({
            "clientName": "IOS",
            "clientVersion": "20.10.4",
            "deviceMake": "Apple",
            "deviceModel": "iPhone16,2",
            "osName": "iPhone",
            "osVersion": "18.3.2.22D82",
            "hl": "ru",
            "gl": "RU"
        });
        let ios_ua = "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)";
        self.fetch_stream_with_client(video_id, ios, ios_ua, "5", "20.10.4")
            .await
    }

    async fn get_lyrics(&self, _track_id: &str) -> Result<Option<Lyrics>, ProviderError> {
        Ok(None)
    }
}
