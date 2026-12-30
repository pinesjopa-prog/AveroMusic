use std::time::{SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use hmac::{Hmac, Mac};
use md5::{Digest, Md5};
use reqwest::Client;
use serde_json::{json, Value};
use sha2::Sha256;
use tokio::sync::RwLock;

use crate::core::models::{
    AccountInfo, Album, AlbumDetails, Artist, ArtistDetails, AudioQuality, ContentKind, Label,
    LabelDetails, Lyrics, LyricsLine, Playlist, ProviderCapabilities, ProviderError, SearchResult,
    StreamSource, Track, WaveSession, WaveSettings,
};
use crate::core::provider::MusicProvider;

const API_BASE: &str = "https://api.music.yandex.net";
const CLIENT_HEADER: &str = "YandexMusicDesktopAppWindows/5.13.2";
const ANDROID_CLIENT_HEADER: &str = "YandexMusicAndroid/24023621";
const FILE_INFO_SIGN_KEY: &str = "kzqU4XhfCaY6B6JTHODeq5";
const LYRICS_SIGN_KEY: &str = "p93jhgh689SBReK6ghtw62";
const DOWNLOAD_SIGN_SALT: &str = "XGRlBW9FXlekgbPrRHuSiA";

type HmacSha256 = Hmac<Sha256>;

#[derive(Clone)]
struct YandexSession {
    token: String,
    account: AccountInfo,
}

pub struct YandexProvider {
    client: Client,
    session: RwLock<Option<YandexSession>>,
}

impl YandexProvider {
    pub fn new() -> Self {
        let client = Client::builder()
            .user_agent("AveroMusic/0.1.0")
            .build()
            .unwrap_or_default();
        Self {
            client,
            session: RwLock::new(None),
        }
    }

    pub async fn login_with_token(&self, raw_token: String) -> Result<AccountInfo, ProviderError> {
        let token = raw_token.trim().to_string();
        if token.is_empty() {
            return Err(ProviderError::Api("Пустой токен".to_string()));
        }

        let resp = self
            .client
            .get(format!("{API_BASE}/account/status"))
            .header("Authorization", format!("OAuth {token}"))
            .header("X-Yandex-Music-Client", CLIENT_HEADER)
            .send()
            .await
            .map_err(|e| ProviderError::Network(e.to_string()))?;

        if !resp.status().is_success() {
            return Err(ProviderError::Api(format!(
                "Ошибка авторизации Яндекс Музыки: HTTP {}",
                resp.status()
            )));
        }

        let body: Value = resp
            .json()
            .await
            .map_err(|e| ProviderError::Api(e.to_string()))?;

        let result = body
            .get("result")
            .ok_or_else(|| ProviderError::Api("Неверный ответ /account/status".to_string()))?;
        let acc = result
            .get("account")
            .ok_or_else(|| ProviderError::Api("Нет данных аккаунта".to_string()))?;

        let uid = value_to_id(acc.get("uid"))
            .ok_or_else(|| ProviderError::Api("Не найден uid пользователя".to_string()))?;
        let login = acc
            .get("login")
            .and_then(|v| v.as_str())
            .unwrap_or("user")
            .to_string();
        let display_name = acc
            .get("displayName")
            .or_else(|| acc.get("fullName"))
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(&login)
            .to_string();
        let has_plus = result
            .get("plus")
            .and_then(|p| p.get("hasPlus"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let account = AccountInfo {
            provider_id: "yandex".to_string(),
            uid,
            login,
            display_name,
            has_plus,
        };

        let mut guard = self.session.write().await;
        *guard = Some(YandexSession {
            token,
            account: account.clone(),
        });

        Ok(account)
    }

    pub async fn logout(&self) {
        let mut guard = self.session.write().await;
        *guard = None;
    }

    pub async fn get_account(&self) -> Option<AccountInfo> {
        self.session.read().await.as_ref().map(|s| s.account.clone())
    }

    async fn session(&self) -> Result<YandexSession, ProviderError> {
        self.session
            .read()
            .await
            .clone()
            .ok_or(ProviderError::NotAuthenticated)
    }

    async fn get_json(&self, path: &str, token: &str) -> Result<Value, ProviderError> {
        let resp = self
            .client
            .get(format!("{API_BASE}{path}"))
            .header("Authorization", format!("OAuth {token}"))
            .header("X-Yandex-Music-Client", CLIENT_HEADER)
            .send()
            .await
            .map_err(|e| ProviderError::Network(e.to_string()))?;

        if !resp.status().is_success() {
            return Err(ProviderError::Api(format!("HTTP {} for {path}", resp.status())));
        }

        resp.json::<Value>()
            .await
            .map_err(|e| ProviderError::Api(e.to_string()))
    }

    pub async fn toggle_like(&self, track_id: &str, liked: bool) -> Result<(), ProviderError> {
        let sess = self.session().await?;
        let action = if liked { "add-multiple" } else { "remove" };
        let url = format!("{API_BASE}/users/{}/likes/tracks/{action}", sess.account.uid);
        let resp = self
            .client
            .post(url)
            .header("Authorization", format!("OAuth {}", sess.token))
            .header("X-Yandex-Music-Client", CLIENT_HEADER)
            .form(&[("track-ids", track_id)])
            .send()
            .await
            .map_err(|e| ProviderError::Network(e.to_string()))?;

        if !resp.status().is_success() {
            return Err(ProviderError::Api(format!(
                "Не удалось обновить лайк: HTTP {}",
                resp.status()
            )));
        }
        Ok(())
    }

    pub async fn get_playlist_tracks(&self, playlist_kind: &str) -> Result<Vec<Track>, ProviderError> {
        let sess = self.session().await?;
        let json = self
            .get_json(
                &format!("/users/{}/playlists/{playlist_kind}", sess.account.uid),
                &sess.token,
            )
            .await?;

        let mut tracks = Vec::new();
        if let Some(items) = json
            .get("result")
            .and_then(|r| r.get("tracks"))
            .and_then(|t| t.as_array())
        {
            for item in items {
                let raw = item.get("track").unwrap_or(item);
                if let Some(t) = parse_track(raw, false) {
                    tracks.push(t);
                }
            }
        }
        Ok(tracks)
    }

    pub async fn get_liked_albums(&self) -> Result<Vec<Album>, ProviderError> {
        let sess = self.session().await?;
        let json = self
            .get_json(&format!("/users/{}/likes/albums", sess.account.uid), &sess.token)
            .await?;

        let mut albums = Vec::new();
        if let Some(items) = json.get("result").and_then(|r| r.as_array()) {
            for item in items {
                let raw = item.get("album").unwrap_or(item);
                if let Some(a) = parse_album(raw) {
                    albums.push(a);
                }
            }
        }
        Ok(albums)
    }

    pub async fn get_album_tracks(&self, album_id: &str) -> Result<AlbumDetails, ProviderError> {
        let sess = self.session().await?;
        let json = self
            .get_json(&format!("/albums/{album_id}/with-tracks"), &sess.token)
            .await?;
        let result = json
            .get("result")
            .ok_or_else(|| ProviderError::Api("Альбом не найден".to_string()))?;
        let album = parse_album(result)
            .ok_or_else(|| ProviderError::Api("Ошибка разбора альбома".to_string()))?;

        let mut tracks = Vec::new();
        if let Some(volumes) = result.get("volumes").and_then(|v| v.as_array()) {
            for vol in volumes {
                if let Some(arr) = vol.as_array() {
                    for raw in arr {
                        if let Some(t) = parse_track(raw, false) {
                            tracks.push(t);
                        }
                    }
                }
            }
        }
        Ok(AlbumDetails { album, tracks })
    }

    pub async fn get_liked_artists(&self) -> Result<Vec<Artist>, ProviderError> {
        let sess = self.session().await?;
        let json = self
            .get_json(
                &format!("/users/{}/likes/artists", sess.account.uid),
                &sess.token,
            )
            .await?;

        let mut artists = Vec::new();
        if let Some(items) = json.get("result").and_then(|r| r.as_array()) {
            for item in items {
                let raw = item.get("artist").unwrap_or(item);
                if let Some(a) = parse_artist(raw) {
                    artists.push(a);
                }
            }
        }
        Ok(artists)
    }

    pub async fn wave_get_tracks(
        &self,
        settings: WaveSettings,
        last_track_id: Option<&str>,
        apply_settings: bool,
        station: Option<&str>,
    ) -> Result<WaveSession, ProviderError> {
        let sess = self.session().await?;
        let station_id = station
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .unwrap_or("user:onyourwave");

        if apply_settings && station_id == "user:onyourwave" {
            let payload = json!({
                "moodEnergy": settings.mood.as_deref().unwrap_or("all"),
                "diversity": settings.character.as_deref().unwrap_or("default"),
                "language": settings.language.as_deref().unwrap_or("any"),
                "type": "rotor",
            });
            let _ = self
                .client
                .post(format!("{API_BASE}/rotor/station/user:onyourwave/settings2"))
                .header("Authorization", format!("OAuth {}", sess.token))
                .header("X-Yandex-Music-Client", CLIENT_HEADER)
                .json(&payload)
                .send()
                .await;
        }

        let path = match last_track_id {
            Some(id) if !id.is_empty() => {
                format!("/rotor/station/{station_id}/tracks?queue={id}")
            }
            _ => format!("/rotor/station/{station_id}/tracks"),
        };

        let json = self.get_json(&path, &sess.token).await?;
        let result = json
            .get("result")
            .ok_or_else(|| ProviderError::Api("Пустой ответ Моей волны".to_string()))?;

        let batch_id = result
            .get("batchId")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        if last_track_id.is_none() && !batch_id.is_empty() {
            let _ = self
                .wave_send_feedback(&batch_id, "radioStarted", None, None, Some(station_id))
                .await;
        }

        let mut tracks = Vec::new();
        if let Some(seq) = result.get("sequence").and_then(|s| s.as_array()) {
            for item in seq {
                if let Some(raw) = item.get("track") {
                    if let Some(t) = parse_track(raw, false) {
                        tracks.push(t);
                    }
                }
            }
        }

        Ok(WaveSession {
            batch_id,
            tracks,
            settings,
        })
    }

    pub async fn playlist_create(&self, title: &str) -> Result<Playlist, ProviderError> {
        let sess = self.session().await?;
        let trimmed = title.trim();
        if trimmed.is_empty() {
            return Err(ProviderError::Api("Пустое название плейлиста".to_string()));
        }
        let resp = self
            .client
            .post(format!("{API_BASE}/users/{}/playlists/create", sess.account.uid))
            .header("Authorization", format!("OAuth {}", sess.token))
            .header("X-Yandex-Music-Client", CLIENT_HEADER)
            .form(&[("title", trimmed), ("visibility", "private")])
            .send()
            .await
            .map_err(|e| ProviderError::Network(e.to_string()))?;

        if !resp.status().is_success() {
            return Err(ProviderError::Api(format!(
                "Не удалось создать плейлист: HTTP {}",
                resp.status()
            )));
        }
        let body: Value = resp
            .json()
            .await
            .map_err(|e| ProviderError::Api(e.to_string()))?;
        let res = body
            .get("result")
            .ok_or_else(|| ProviderError::Api("Пустой ответ при создании плейлиста".to_string()))?;
        parse_playlist(res)
            .ok_or_else(|| ProviderError::Api("Ошибка разбора созданного плейлиста".to_string()))
    }

    pub async fn playlist_add_track(
        &self,
        playlist_kind: &str,
        track_id: &str,
        album_id: Option<&str>,
    ) -> Result<(), ProviderError> {
        let sess = self.session().await?;
        let info = self
            .get_json(
                &format!("/users/{}/playlists/{playlist_kind}", sess.account.uid),
                &sess.token,
            )
            .await?;
        let revision = info
            .get("result")
            .and_then(|r| r.get("revision"))
            .and_then(|v| v.as_u64())
            .unwrap_or(1);

        let track_obj = match album_id {
            Some(aid) if !aid.is_empty() => json!({ "id": track_id, "albumId": aid }),
            _ => json!({ "id": track_id }),
        };
        let diff = json!([{
            "op": "insert",
            "at": 0,
            "tracks": [track_obj]
        }])
        .to_string();
        let rev_str = revision.to_string();

        let resp = self
            .client
            .post(format!(
                "{API_BASE}/users/{}/playlists/{playlist_kind}/change-relative",
                sess.account.uid
            ))
            .header("Authorization", format!("OAuth {}", sess.token))
            .header("X-Yandex-Music-Client", CLIENT_HEADER)
            .form(&[("diff", diff.as_str()), ("revision", rev_str.as_str())])
            .send()
            .await
            .map_err(|e| ProviderError::Network(e.to_string()))?;

        if !resp.status().is_success() {
            return Err(ProviderError::Api(format!(
                "Не удалось добавить трек в плейлист: HTTP {}",
                resp.status()
            )));
        }
        Ok(())
    }

    pub async fn playlist_remove_track(
        &self,
        playlist_kind: &str,
        track_id: &str,
    ) -> Result<(), ProviderError> {
        let sess = self.session().await?;
        let info = self
            .get_json(
                &format!("/users/{}/playlists/{playlist_kind}", sess.account.uid),
                &sess.token,
            )
            .await?;
        let result = info
            .get("result")
            .ok_or_else(|| ProviderError::Api("Плейлист не найден".to_string()))?;
        let revision = result
            .get("revision")
            .and_then(|v| v.as_u64())
            .unwrap_or(1);

        let idx = result
            .get("tracks")
            .and_then(|t| t.as_array())
            .and_then(|arr| {
                arr.iter().position(|item| {
                    let raw = item.get("track").unwrap_or(item);
                    value_to_id(raw.get("id")).as_deref() == Some(track_id)
                })
            })
            .ok_or_else(|| ProviderError::Api("Трек не найден в плейлисте".to_string()))?;

        let diff = json!([{
            "op": "delete",
            "from": idx,
            "to": idx + 1
        }])
        .to_string();
        let rev_str = revision.to_string();

        let resp = self
            .client
            .post(format!(
                "{API_BASE}/users/{}/playlists/{playlist_kind}/change-relative",
                sess.account.uid
            ))
            .header("Authorization", format!("OAuth {}", sess.token))
            .header("X-Yandex-Music-Client", CLIENT_HEADER)
            .form(&[("diff", diff.as_str()), ("revision", rev_str.as_str())])
            .send()
            .await
            .map_err(|e| ProviderError::Network(e.to_string()))?;

        if !resp.status().is_success() {
            return Err(ProviderError::Api(format!(
                "Не удалось удалить трек из плейлиста: HTTP {}",
                resp.status()
            )));
        }
        Ok(())
    }

    pub async fn get_artist_details(&self, artist_id: &str) -> Result<ArtistDetails, ProviderError> {
        let sess = self.session().await?;
        let json = self
            .get_json(&format!("/artists/{artist_id}/brief-info"), &sess.token)
            .await?;
        let result = json
            .get("result")
            .ok_or_else(|| ProviderError::Api("Исполнитель не найден".to_string()))?;

        let artist = result
            .get("artist")
            .and_then(parse_artist)
            .unwrap_or_else(|| Artist {
                id: artist_id.to_string(),
                provider_id: "yandex".to_string(),
                name: "Исполнитель".to_string(),
                cover_url: None,
            });

        let tracks = result
            .get("popularTracks")
            .and_then(|v| v.as_array())
            .map(|arr| arr.iter().filter_map(|t| parse_track(t, false)).collect())
            .unwrap_or_default();

        let mut albums = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for key in ["albums", "alsoAlbums"] {
            if let Some(arr) = result.get(key).and_then(|v| v.as_array()) {
                for raw in arr {
                    if let Some(al) = parse_album(raw) {
                        if seen.insert(al.id.clone()) {
                            albums.push(al);
                        }
                    }
                }
            }
        }

        Ok(ArtistDetails {
            artist,
            tracks,
            albums,
        })
    }

    pub async fn get_label_details(
        &self,
        label_id: &str,
        label_name: Option<&str>,
    ) -> Result<LabelDetails, ProviderError> {
        let sess = self.session().await?;
        let mut albums = Vec::new();
        let mut artists = Vec::new();

        if let Ok(json) = self
            .get_json(
                &format!("/labels/{label_id}/albums?page=0&page-size=40"),
                &sess.token,
            )
            .await
        {
            if let Some(arr) = json
                .get("result")
                .and_then(|r| r.get("albums"))
                .and_then(|v| v.as_array())
            {
                albums = arr.iter().filter_map(parse_album).collect();
            }
        }

        if let Ok(json) = self
            .get_json(
                &format!("/labels/{label_id}/artists?page=0&page-size=40"),
                &sess.token,
            )
            .await
        {
            if let Some(arr) = json
                .get("result")
                .and_then(|r| r.get("artists"))
                .and_then(|v| v.as_array())
            {
                artists = arr.iter().filter_map(parse_artist).collect();
            }
        }

        Ok(LabelDetails {
            label: Label {
                id: label_id.to_string(),
                name: label_name.unwrap_or("Лейбл").to_string(),
            },
            albums,
            artists,
        })
    }

    pub async fn playlist_rename(
        &self,
        playlist_kind: &str,
        title: &str,
    ) -> Result<Playlist, ProviderError> {
        let sess = self.session().await?;
        let resp = self
            .client
            .post(format!(
                "{API_BASE}/users/{}/playlists/{playlist_kind}/name",
                sess.account.uid
            ))
            .header("Authorization", format!("OAuth {}", sess.token))
            .header("X-Yandex-Music-Client", CLIENT_HEADER)
            .form(&[("value", title)])
            .send()
            .await
            .map_err(|e| ProviderError::Network(e.to_string()))?;

        if !resp.status().is_success() {
            return Err(ProviderError::Api(format!(
                "Не удалось переименовать плейлист: HTTP {}",
                resp.status()
            )));
        }

        let body: Value = resp
            .json()
            .await
            .map_err(|e| ProviderError::Api(e.to_string()))?;
        body.get("result")
            .and_then(parse_playlist)
            .ok_or_else(|| ProviderError::Api("Неверный ответ при переименовании".to_string()))
    }

    pub async fn playlist_delete(&self, playlist_kind: &str) -> Result<(), ProviderError> {
        let sess = self.session().await?;
        let resp = self
            .client
            .post(format!(
                "{API_BASE}/users/{}/playlists/{playlist_kind}/delete",
                sess.account.uid
            ))
            .header("Authorization", format!("OAuth {}", sess.token))
            .header("X-Yandex-Music-Client", CLIENT_HEADER)
            .send()
            .await
            .map_err(|e| ProviderError::Network(e.to_string()))?;

        if !resp.status().is_success() {
            return Err(ProviderError::Api(format!(
                "Не удалось удалить плейлист: HTTP {}",
                resp.status()
            )));
        }
        Ok(())
    }

    pub async fn playlist_set_visibility(
        &self,
        playlist_kind: &str,
        visibility: &str,
    ) -> Result<Playlist, ProviderError> {
        let sess = self.session().await?;
        let resp = self
            .client
            .post(format!(
                "{API_BASE}/users/{}/playlists/{playlist_kind}/visibility",
                sess.account.uid
            ))
            .header("Authorization", format!("OAuth {}", sess.token))
            .header("X-Yandex-Music-Client", CLIENT_HEADER)
            .form(&[("value", visibility)])
            .send()
            .await
            .map_err(|e| ProviderError::Network(e.to_string()))?;

        if !resp.status().is_success() {
            return Err(ProviderError::Api(format!(
                "Не удалось изменить видимость плейлиста: HTTP {}",
                resp.status()
            )));
        }

        let body: Value = resp
            .json()
            .await
            .map_err(|e| ProviderError::Api(e.to_string()))?;
        body.get("result")
            .and_then(parse_playlist)
            .ok_or_else(|| ProviderError::Api("Неверный ответ при смене видимости".to_string()))
    }

    pub async fn playlist_move_track(
        &self,
        playlist_kind: &str,
        from_idx: usize,
        to_idx: usize,
    ) -> Result<(), ProviderError> {
        if from_idx == to_idx {
            return Ok(());
        }
        let sess = self.session().await?;
        let info = self
            .get_json(
                &format!("/users/{}/playlists/{playlist_kind}", sess.account.uid),
                &sess.token,
            )
            .await?;
        let result = info
            .get("result")
            .ok_or_else(|| ProviderError::Api("Плейлист не найден".to_string()))?;
        let revision = result
            .get("revision")
            .and_then(|v| v.as_u64())
            .unwrap_or(1);
        let tracks = result
            .get("tracks")
            .and_then(|t| t.as_array())
            .ok_or_else(|| ProviderError::Api("Треки плейлиста не найдены".to_string()))?;

        if from_idx >= tracks.len() || to_idx >= tracks.len() {
            return Err(ProviderError::Api("Некорректный индекс трека".to_string()));
        }

        let item = &tracks[from_idx];
        let raw = item.get("track").unwrap_or(item);
        let track_id = value_to_id(raw.get("id"))
            .ok_or_else(|| ProviderError::Api("Не найден ID трека".to_string()))?;
        let album_id = item
            .get("albumId")
            .and_then(|v| value_to_id(Some(v)))
            .or_else(|| {
                raw.get("albums")
                    .and_then(|a| a.as_array())
                    .and_then(|arr| arr.first())
                    .and_then(|al| value_to_id(al.get("id")))
            });

        let mut track_obj = json!({ "id": track_id });
        if let Some(aid) = album_id {
            track_obj["albumId"] = json!(aid);
        }

        let diff = json!([
            {
                "op": "delete",
                "from": from_idx,
                "to": from_idx + 1
            },
            {
                "op": "insert",
                "at": to_idx,
                "tracks": [track_obj]
            }
        ])
        .to_string();
        let rev_str = revision.to_string();

        let resp = self
            .client
            .post(format!(
                "{API_BASE}/users/{}/playlists/{playlist_kind}/change-relative",
                sess.account.uid
            ))
            .header("Authorization", format!("OAuth {}", sess.token))
            .header("X-Yandex-Music-Client", CLIENT_HEADER)
            .form(&[("diff", diff.as_str()), ("revision", rev_str.as_str())])
            .send()
            .await
            .map_err(|e| ProviderError::Network(e.to_string()))?;

        if !resp.status().is_success() {
            return Err(ProviderError::Api(format!(
                "Не удалось переместить трек: HTTP {}",
                resp.status()
            )));
        }
        Ok(())
    }

    pub async fn wave_send_feedback(
        &self,
        batch_id: &str,
        feedback_type: &str,
        track_id: Option<&str>,
        total_played_seconds: Option<f64>,
        station: Option<&str>,
    ) -> Result<(), ProviderError> {
        let sess = self.session().await?;
        let station_id = station
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .unwrap_or("user:onyourwave");
        let mut payload = json!({
            "type": feedback_type,
            "timestamp": now_iso_approx(),
        });
        if let Some(tid) = track_id {
            payload["trackId"] = json!(tid);
        }
        if let Some(secs) = total_played_seconds {
            payload["totalPlayedSeconds"] = json!(secs);
        }

        let resp = self
            .client
            .post(format!(
                "{API_BASE}/rotor/station/{station_id}/feedback?batch-id={batch_id}"
            ))
            .header("Authorization", format!("OAuth {}", sess.token))
            .header("X-Yandex-Music-Client", CLIENT_HEADER)
            .json(&payload)
            .send()
            .await
            .map_err(|e| ProviderError::Network(e.to_string()))?;

        if !resp.status().is_success() {
            return Err(ProviderError::Api(format!(
                "Ошибка отправки фидбека: HTTP {}",
                resp.status()
            )));
        }
        Ok(())
    }

    async fn fetch_file_info(
        &self,
        token: &str,
        track_id: &str,
        quality: AudioQuality,
    ) -> Result<StreamSource, ProviderError> {
        let ts = unix_ts();
        let q = match quality {
            AudioQuality::Lossless => "lossless",
            AudioQuality::High | AudioQuality::Standard => "nq",
        };
        let codecs = "flac,aac,he-aac,mp3";
        let transports = "raw";
        let raw = format!("{ts}{track_id}{q}{}{transports}", codecs.replace(',', ""));
        let sign = sign_hmac_sha256_trim(FILE_INFO_SIGN_KEY, &raw);

        let resp = self
            .client
            .get(format!("{API_BASE}/get-file-info"))
            .header("Authorization", format!("OAuth {token}"))
            .header("X-Yandex-Music-Client", CLIENT_HEADER)
            .query(&[
                ("ts", ts.to_string()),
                ("trackId", track_id.to_string()),
                ("quality", q.to_string()),
                ("codecs", codecs.to_string()),
                ("transports", transports.to_string()),
                ("sign", sign),
            ])
            .send()
            .await
            .map_err(|e| ProviderError::Network(e.to_string()))?;

        if !resp.status().is_success() {
            return Err(ProviderError::Api(format!("get-file-info HTTP {}", resp.status())));
        }

        let body: Value = resp
            .json()
            .await
            .map_err(|e| ProviderError::Api(e.to_string()))?;

        let info = body
            .get("result")
            .and_then(|r| r.get("downloadInfo"))
            .ok_or_else(|| ProviderError::Api("No downloadInfo".to_string()))?;

        let url = info
            .get("url")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| ProviderError::Api("Empty stream URL".to_string()))?
            .to_string();

        let codec = info
            .get("codec")
            .and_then(|v| v.as_str())
            .unwrap_or("mp3")
            .to_string();
        let bitrate_kbps = info
            .get("bitrate")
            .and_then(|v| v.as_u64())
            .map(|b| b as u32);

        let resolved_quality = if codec.contains("flac") {
            AudioQuality::Lossless
        } else if bitrate_kbps.unwrap_or(0) >= 256 {
            AudioQuality::High
        } else {
            AudioQuality::Standard
        };

        Ok(StreamSource {
            url,
            quality: resolved_quality,
            codec,
            bitrate_kbps,
        })
    }

    async fn fetch_legacy_download_info(
        &self,
        token: &str,
        track_id: &str,
    ) -> Result<StreamSource, ProviderError> {
        let json = self
            .get_json(&format!("/tracks/{track_id}/download-info"), token)
            .await?;

        let items = json
            .get("result")
            .and_then(|r| r.as_array())
            .ok_or_else(|| ProviderError::Api("No download-info list".to_string()))?;

        let best = items
            .iter()
            .max_by_key(|item| {
                item.get("bitrateInKbps")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0)
            })
            .ok_or_else(|| ProviderError::Api("No stream variant".to_string()))?;

        let info_url = best
            .get("downloadInfoUrl")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ProviderError::Api("No downloadInfoUrl".to_string()))?;
        let codec = best
            .get("codec")
            .and_then(|v| v.as_str())
            .unwrap_or("mp3")
            .to_string();
        let bitrate_kbps = best
            .get("bitrateInKbps")
            .and_then(|v| v.as_u64())
            .map(|b| b as u32);

        let xml = self
            .client
            .get(info_url)
            .send()
            .await
            .map_err(|e| ProviderError::Network(e.to_string()))?
            .text()
            .await
            .map_err(|e| ProviderError::Api(e.to_string()))?;

        let host = extract_xml_tag(&xml, "host")
            .ok_or_else(|| ProviderError::Api("No host in XML".to_string()))?;
        let path = extract_xml_tag(&xml, "path")
            .ok_or_else(|| ProviderError::Api("No path in XML".to_string()))?;
        let ts = extract_xml_tag(&xml, "ts")
            .ok_or_else(|| ProviderError::Api("No ts in XML".to_string()))?;
        let s = extract_xml_tag(&xml, "s")
            .ok_or_else(|| ProviderError::Api("No s in XML".to_string()))?;

        let path_trimmed = path.trim_start_matches('/');
        let mut hasher = Md5::new();
        hasher.update(format!("{DOWNLOAD_SIGN_SALT}{path_trimmed}{s}").as_bytes());
        let sign = format!("{:x}", hasher.finalize());

        let url = format!("https://{host}/get-{codec}/{sign}/{ts}{path}");
        let quality = if bitrate_kbps.unwrap_or(0) >= 256 {
            AudioQuality::High
        } else {
            AudioQuality::Standard
        };

        Ok(StreamSource {
            url,
            quality,
            codec,
            bitrate_kbps,
        })
    }
}

impl Default for YandexProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl MusicProvider for YandexProvider {
    fn id(&self) -> &'static str {
        "yandex"
    }

    fn name(&self) -> &'static str {
        "Яндекс Музыка"
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            wave: true,
            lossless: true,
            lyrics: true,
            downloads: true,
            likes: true,
        }
    }

    fn is_authenticated(&self) -> bool {
        self.session
            .try_read()
            .map(|g| g.is_some())
            .unwrap_or(false)
    }

    async fn search(&self, query: &str) -> Result<SearchResult, ProviderError> {
        let sess = self.session().await?;
        let encoded = url::form_urlencoded::byte_serialize(query.as_bytes()).collect::<String>();
        let json = self
            .get_json(&format!("/search?text={encoded}&type=all&page=0"), &sess.token)
            .await?;

        let result = json.get("result").unwrap_or(&Value::Null);
        let mut out = SearchResult::default();

        if let Some(arr) = result
            .get("tracks")
            .and_then(|t| t.get("results"))
            .and_then(|r| r.as_array())
        {
            out.tracks = arr.iter().filter_map(|v| parse_track(v, false)).collect();
        }
        if let Some(arr) = result
            .get("albums")
            .and_then(|t| t.get("results"))
            .and_then(|r| r.as_array())
        {
            out.albums = arr.iter().filter_map(parse_album).collect();
        }
        if let Some(arr) = result
            .get("artists")
            .and_then(|t| t.get("results"))
            .and_then(|r| r.as_array())
        {
            out.artists = arr.iter().filter_map(parse_artist).collect();
        }
        if let Some(arr) = result
            .get("playlists")
            .and_then(|t| t.get("results"))
            .and_then(|r| r.as_array())
        {
            out.playlists = arr.iter().filter_map(parse_playlist).collect();
        }

        Ok(out)
    }

    async fn get_liked_tracks(&self) -> Result<Vec<Track>, ProviderError> {
        let sess = self.session().await?;
        let json = self
            .get_json(&format!("/users/{}/likes/tracks", sess.account.uid), &sess.token)
            .await?;

        let ids: Vec<String> = json
            .get("result")
            .and_then(|r| r.get("library"))
            .and_then(|l| l.get("tracks"))
            .and_then(|t| t.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|item| value_to_id(item.get("id")))
                    .collect()
            })
            .unwrap_or_default();

        let mut tracks = Vec::new();
        for chunk in ids.iter().take(300).cloned().collect::<Vec<_>>().chunks(100) {
            let joined = chunk.join(",");
            let resp = self
                .client
                .post(format!("{API_BASE}/tracks"))
                .header("Authorization", format!("OAuth {}", sess.token))
                .header("X-Yandex-Music-Client", CLIENT_HEADER)
                .form(&[("track-ids", joined.as_str())])
                .send()
                .await
                .map_err(|e| ProviderError::Network(e.to_string()))?;

            if !resp.status().is_success() {
                continue;
            }
            if let Ok(body) = resp.json::<Value>().await {
                if let Some(arr) = body.get("result").and_then(|r| r.as_array()) {
                    for raw in arr {
                        if let Some(t) = parse_track(raw, true) {
                            tracks.push(t);
                        }
                    }
                }
            }
        }
        Ok(tracks)
    }

    async fn get_playlists(&self) -> Result<Vec<Playlist>, ProviderError> {
        let sess = self.session().await?;
        let json = self
            .get_json(
                &format!("/users/{}/playlists/list", sess.account.uid),
                &sess.token,
            )
            .await?;

        let playlists = json
            .get("result")
            .and_then(|r| r.as_array())
            .map(|arr| arr.iter().filter_map(parse_playlist).collect())
            .unwrap_or_default();

        Ok(playlists)
    }

    async fn get_track_stream(
        &self,
        track_id: &str,
        quality: AudioQuality,
    ) -> Result<StreamSource, ProviderError> {
        let sess = self.session().await?;
        match self.fetch_file_info(&sess.token, track_id, quality).await {
            Ok(source) => Ok(source),
            Err(_) => self.fetch_legacy_download_info(&sess.token, track_id).await,
        }
    }

    async fn get_lyrics(&self, track_id: &str) -> Result<Option<Lyrics>, ProviderError> {
        let sess = self.session().await?;
        let strategies: [(&str, &str, bool); 2] = [
            (ANDROID_CLIENT_HEADER, LYRICS_SIGN_KEY, false),
            (CLIENT_HEADER, FILE_INFO_SIGN_KEY, true),
        ];

        for (client_hdr, key, trim) in strategies {
            for format in ["LRC", "TEXT"] {
                let ts = unix_ts();
                let data = format!("{track_id}{ts}");
                let sign = if trim {
                    sign_hmac_sha256_trim(key, &data)
                } else {
                    sign_hmac_sha256(key, &data)
                };

                let resp = self
                    .client
                    .get(format!("{API_BASE}/tracks/{track_id}/lyrics"))
                    .header("Authorization", format!("OAuth {}", sess.token))
                    .header("X-Yandex-Music-Client", client_hdr)
                    .query(&[
                        ("format", format),
                        ("timeStamp", &ts.to_string()),
                        ("sign", &sign),
                    ])
                    .send()
                    .await;

                let Ok(resp) = resp else { continue };
                if !resp.status().is_success() {
                    eprintln!(
                        "[avero-lyrics] {client_hdr} {format} HTTP {}",
                        resp.status()
                    );
                    continue;
                }
                let Ok(body) = resp.json::<Value>().await else {
                    continue;
                };
                let Some(url) = body
                    .get("result")
                    .and_then(|r| r.get("downloadUrl"))
                    .and_then(|v| v.as_str())
                else {
                    continue;
                };

                let Ok(text_resp) = self.client.get(url).send().await else {
                    eprintln!("[avero-lyrics] failed downloading lyrics URL");
                    continue;
                };
                if !text_resp.status().is_success() {
                    eprintln!(
                        "[avero-lyrics] downloadUrl HTTP {}",
                        text_resp.status()
                    );
                    continue;
                }
                if let Ok(raw_text) = text_resp.text().await {
                    if raw_text.trim().is_empty() {
                        continue;
                    }
                    let lines = parse_lrc(&raw_text);
                    if !lines.is_empty() {
                        return Ok(Some(Lyrics {
                            synced: true,
                            lines,
                            plain: None,
                        }));
                    }
                    return Ok(Some(Lyrics {
                        synced: false,
                        lines: Vec::new(),
                        plain: Some(raw_text),
                    }));
                }
            }
        }

        // Fallback to /tracks/{id}/supplement for plain lyrics
        if let Ok(supp) = self
            .get_json(&format!("/tracks/{track_id}/supplement"), &sess.token)
            .await
        {
            if let Some(full) = supp
                .get("result")
                .and_then(|r| r.get("lyrics"))
                .and_then(|l| l.get("fullLyrics").or_else(|| l.get("text")))
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
            {
                return Ok(Some(Lyrics {
                    synced: false,
                    lines: Vec::new(),
                    plain: Some(full.to_string()),
                }));
            }
        }

        Ok(None)
    }
}

fn unix_ts() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn now_iso_approx() -> String {
    let secs = unix_ts() as i64;
    let days = secs.div_euclid(86_400);
    let sec_of_day = secs.rem_euclid(86_400);
    let hour = sec_of_day / 3600;
    let minute = (sec_of_day % 3600) / 60;
    let second = sec_of_day % 60;

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };

    format!("{year:04}-{m:02}-{d:02}T{hour:02}:{minute:02}:{second:02}Z")
}

fn sign_hmac_sha256(key: &str, data: &str) -> String {
    let mut mac = HmacSha256::new_from_slice(key.as_bytes()).expect("HMAC accepts any key size");
    mac.update(data.as_bytes());
    BASE64.encode(mac.finalize().into_bytes())
}

fn sign_hmac_sha256_trim(key: &str, data: &str) -> String {
    let encoded = sign_hmac_sha256(key, data);
    if encoded.ends_with('=') {
        encoded[..encoded.len() - 1].to_string()
    } else {
        encoded
    }
}

fn extract_xml_tag(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&close)? + start;
    Some(xml[start..end].to_string())
}

fn value_to_id(v: Option<&Value>) -> Option<String> {
    match v? {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn format_cover_url(uri: Option<&str>, size: &str) -> Option<String> {
    let raw = uri?.trim();
    if raw.is_empty() {
        return None;
    }
    let replaced = raw.replace("%%", size);
    if replaced.starts_with("http://") || replaced.starts_with("https://") {
        Some(replaced)
    } else {
        Some(format!("https://{replaced}"))
    }
}

fn detect_content_kind(val: &Value) -> ContentKind {
    let kind = val
        .get("type")
        .or_else(|| val.get("metaType"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_lowercase();

    if kind.contains("podcast") {
        ContentKind::Podcast
    } else if kind.contains("audiobook")
        || kind.contains("book")
        || kind.contains("fairy-tale")
        || kind.contains("poetry")
    {
        ContentKind::Audiobook
    } else {
        ContentKind::Music
    }
}

fn parse_artist(val: &Value) -> Option<Artist> {
    let id = value_to_id(val.get("id"))?;
    let name = val
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("Unknown")
        .to_string();
    let cover_uri = val
        .get("cover")
        .and_then(|c| c.get("uri"))
        .and_then(|u| u.as_str());
    Some(Artist {
        id,
        provider_id: "yandex".to_string(),
        name,
        cover_url: format_cover_url(cover_uri, "200x200"),
    })
}

fn parse_album(val: &Value) -> Option<Album> {
    let id = value_to_id(val.get("id"))?;
    let title = val
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or("Unknown Album")
        .to_string();
    let year = val
        .get("year")
        .and_then(|v| v.as_u64())
        .map(|y| y as u16);
    let cover_uri = val
        .get("coverUri")
        .or_else(|| val.get("ogImage"))
        .and_then(|v| v.as_str());
    let artists = val
        .get("artists")
        .and_then(|a| a.as_array())
        .map(|arr| arr.iter().filter_map(parse_artist).collect())
        .unwrap_or_default();
    let labels = val
        .get("labels")
        .and_then(|l| l.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| {
                    if let Some(name) = item.as_str() {
                        Some(Label {
                            id: name.to_string(),
                            name: name.to_string(),
                        })
                    } else {
                        let name = item.get("name").and_then(|v| v.as_str())?;
                        let id = value_to_id(item.get("id")).unwrap_or_else(|| name.to_string());
                        Some(Label {
                            id,
                            name: name.to_string(),
                        })
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    Some(Album {
        id,
        provider_id: "yandex".to_string(),
        title,
        year,
        cover_url: format_cover_url(cover_uri, "400x400"),
        artists,
        content_kind: detect_content_kind(val),
        labels,
    })
}

fn parse_track(val: &Value, liked: bool) -> Option<Track> {
    let id = value_to_id(val.get("id"))?;
    let title = val
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or("Untitled")
        .to_string();
    let artists = val
        .get("artists")
        .and_then(|a| a.as_array())
        .map(|arr| arr.iter().filter_map(parse_artist).collect())
        .unwrap_or_default();
    let album = val
        .get("albums")
        .and_then(|a| a.as_array())
        .and_then(|arr| arr.first())
        .and_then(parse_album);
    let duration_ms = val
        .get("durationMs")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    let cover_uri = val
        .get("coverUri")
        .or_else(|| val.get("ogImage"))
        .and_then(|v| v.as_str());
    let cover_url = format_cover_url(cover_uri, "100x100")
        .or_else(|| album.as_ref().and_then(|a| a.cover_url.clone()));

    let mut content_kind = detect_content_kind(val);
    if content_kind == ContentKind::Music {
        if let Some(a) = &album {
            if a.content_kind != ContentKind::Music {
                content_kind = a.content_kind;
            }
        }
    }

    Some(Track {
        id,
        provider_id: "yandex".to_string(),
        title,
        artists,
        album,
        duration_ms,
        cover_url,
        content_kind,
        liked,
        available_qualities: vec![
            AudioQuality::Standard,
            AudioQuality::High,
            AudioQuality::Lossless,
        ],
    })
}

fn parse_playlist(val: &Value) -> Option<Playlist> {
    let id = value_to_id(val.get("kind").or_else(|| val.get("id")))?;
    let title = val
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or("Плейлист")
        .to_string();
    let description = val
        .get("description")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    let cover_uri = val
        .get("cover")
        .and_then(|c| c.get("uri").or_else(|| c.get("itemsUri").and_then(|arr| arr.get(0))))
        .or_else(|| val.get("ogImage"))
        .and_then(|v| v.as_str());
    let track_count = val
        .get("trackCount")
        .and_then(|v| v.as_u64())
        .unwrap_or(0) as u32;
    let visibility = val
        .get("visibility")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    Some(Playlist {
        id,
        provider_id: "yandex".to_string(),
        title,
        description,
        cover_url: format_cover_url(cover_uri, "400x400"),
        track_count,
        visibility,
    })
}

fn parse_lrc(raw: &str) -> Vec<LyricsLine> {
    let mut lines = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with('[') {
            continue;
        }
        let Some(close_idx) = trimmed.find(']') else {
            continue;
        };
        let ts_str = &trimmed[1..close_idx];
        let text = trimmed[close_idx + 1..].trim().to_string();
        if let Some(time_ms) = parse_lrc_time(ts_str) {
            lines.push(LyricsLine { time_ms, text });
        }
    }
    lines
}

fn parse_lrc_time(s: &str) -> Option<u64> {
    let mut parts = s.split(':');
    let mins: u64 = parts.next()?.parse().ok()?;
    let rest = parts.next()?;
    let (secs_str, frac) = if let Some(dot) = rest.find('.') {
        (&rest[..dot], &rest[dot + 1..])
    } else if let Some(colon) = parts.next() {
        (rest, colon)
    } else {
        (rest, "0")
    };
    let secs: u64 = secs_str.parse().ok()?;
    let ms: u64 = match frac.len() {
        0 => 0,
        1 => frac.parse::<u64>().ok()? * 100,
        2 => frac.parse::<u64>().ok()? * 10,
        _ => frac[..3].parse::<u64>().ok()?,
    };
    Some(mins * 60_000 + secs * 1_000 + ms)
}
