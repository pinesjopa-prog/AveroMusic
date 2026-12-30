pub mod audio;
pub mod auth;
pub mod cache;
pub mod config;
pub mod core;
pub mod downloads;
pub mod integrations;
pub mod likes;
pub mod providers;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, State, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
use url::Url;

use crate::audio::engine::{list_output_devices, AudioEngine};
use crate::auth::AuthStore;
use crate::cache::{CacheManager, CacheStats};
use crate::config::{AppSettings, ConfigManager};
use crate::core::models::{
    AccountInfo, Album, AlbumDetails, Artist, ArtistDetails, AudioQuality, LabelDetails, Lyrics,
    Playlist, ProviderInfo, SearchResult, StreamSource, Track, WaveSession, WaveSettings,
};
use crate::core::provider::{MusicProvider, ProviderRegistry};
use crate::downloads::{DownloadManager, DownloadedTrack};
use crate::integrations::bridge::MusicBridgeManager;
use crate::integrations::discord::DiscordRpcManager;
use crate::integrations::smtc::SmtcManager;
use crate::likes::ExternalLikesStore;
use crate::providers::soundcloud::SoundcloudProvider;
use crate::providers::yandex::YandexProvider;
use crate::providers::youtube::YoutubeProvider;

const YANDEX_OAUTH_URL: &str =
    "https://oauth.yandex.ru/authorize?response_type=token&client_id=23cabbbdc6cd418abb4b39c32c41195d";

pub struct AppState {
    pub config: ConfigManager,
    pub auth: Arc<AuthStore>,
    pub yandex: Arc<YandexProvider>,
    pub youtube: Arc<YoutubeProvider>,
    pub soundcloud: Arc<SoundcloudProvider>,
    pub external_likes: Arc<ExternalLikesStore>,
    pub providers: ProviderRegistry,
    pub audio: Arc<AudioEngine>,
    pub downloads: Arc<DownloadManager>,
    pub cache: Arc<CacheManager>,
    pub smtc: Arc<SmtcManager>,
    pub discord: Arc<DiscordRpcManager>,
    pub bridge: Arc<MusicBridgeManager>,
    pub http: reqwest::Client,
    pub last_zoom: Mutex<f64>,
}

fn sync_global_shortcuts(app: &AppHandle, enabled: bool) {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    if !enabled {
        return;
    }

    let bindings: [(Shortcut, &'static str); 6] = [
        (Shortcut::new(None, Code::MediaPlayPause), "play-pause"),
        (Shortcut::new(None, Code::MediaTrackNext), "next"),
        (Shortcut::new(None, Code::MediaTrackPrevious), "prev"),
        (
            Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyP),
            "play-pause",
        ),
        (
            Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::ArrowRight),
            "next",
        ),
        (
            Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::ArrowLeft),
            "prev",
        ),
    ];

    for (shortcut, action) in bindings {
        let _ = gs.on_shortcut(shortcut, move |app_handle, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                let _ = app_handle.emit("media-control", action);
            }
        });
    }
}

fn compute_effective_zoom(logical_width: f64, ui_scale: f32, auto_scale: bool) -> f64 {
    let manual = (ui_scale as f64).clamp(0.85, 1.5);
    let auto_factor = if !auto_scale {
        1.0
    } else if logical_width < 1100.0 {
        (0.92 + ((logical_width - 880.0).max(0.0) / 220.0) * 0.08).clamp(0.92, 1.0)
    } else {
        (1.0 + ((logical_width - 1100.0) / 1400.0) * 0.35).clamp(1.0, 1.35)
    };
    (manual * auto_factor).clamp(0.8, 1.75)
}

fn apply_main_zoom(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let (Ok(size), Ok(scale_factor)) = (window.inner_size(), window.scale_factor()) else {
        return;
    };
    if scale_factor <= 0.0 {
        return;
    }
    let logical_width = size.width as f64 / scale_factor;
    let state = app.state::<AppState>();
    let appearance = state.config.get().appearance;
    let next_zoom = compute_effective_zoom(logical_width, appearance.ui_scale, appearance.auto_scale);

    let should_apply = match state.last_zoom.lock() {
        Ok(mut last) => {
            if (*last - next_zoom).abs() > 0.005 {
                *last = next_zoom;
                true
            } else {
                false
            }
        }
        Err(_) => true,
    };

    if should_apply {
        let _ = window.set_zoom(next_zoom);
    }
}

fn extract_token_from_url(url: &Url) -> Option<String> {
    if let Some(frag) = url.fragment() {
        for pair in frag.split('&') {
            if let Some(val) = pair.strip_prefix("access_token=") {
                if !val.is_empty() {
                    return Some(val.to_string());
                }
            }
        }
    }
    for (k, v) in url.query_pairs() {
        if k == "access_token" && !v.is_empty() {
            return Some(v.into_owned());
        }
    }
    let raw = url.as_str();
    if let Some(idx) = raw.find("access_token=") {
        let rest = &raw[idx + "access_token=".len()..];
        let end = rest.find(['&', '#']).unwrap_or(rest.len());
        let token = &rest[..end];
        if !token.is_empty() {
            return Some(token.to_string());
        }
    }
    None
}

fn complete_oauth(handle: AppHandle, token: String) {
    tauri::async_runtime::spawn(async move {
        if let Some(win) = handle.get_webview_window("yandex-oauth") {
            let _ = win.close();
        }
        let state = handle.state::<AppState>();
        match state.yandex.login_with_token(token.clone()).await {
            Ok(account) => {
                let _ = state.auth.set_token("yandex", token);
                let _ = handle.emit("auth-updated", &account);
            }
            Err(err) => {
                let _ = handle.emit("auth-error", err.to_string());
            }
        }
    });
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> AppSettings {
    state.config.get()
}

#[tauri::command]
fn update_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<AppSettings, String> {
    let saved = state.config.update(settings)?;
    state.audio.set_eq(
        saved.audio.eq_enabled,
        saved.audio.preamp_db,
        saved.audio.eq_bands,
    );
    state
        .audio
        .set_output_device(saved.audio.output_device.clone());
    state.audio.set_normalize(saved.audio.normalize_volume);
    state
        .discord
        .set_enabled(saved.integrations.discord_rpc_enabled);
    state
        .discord
        .set_client_id(saved.integrations.discord_client_id.clone());
    sync_global_shortcuts(&app, saved.integrations.global_hotkeys_enabled);
    apply_main_zoom(&app);
    app.emit("settings-updated", &saved)
        .map_err(|e| format!("Failed to emit settings-updated: {e}"))?;
    Ok(saved)
}

#[tauri::command]
fn reset_settings(app: AppHandle, state: State<'_, AppState>) -> Result<AppSettings, String> {
    let saved = state.config.update(AppSettings::default())?;
    state.audio.set_eq(
        saved.audio.eq_enabled,
        saved.audio.preamp_db,
        saved.audio.eq_bands,
    );
    state
        .audio
        .set_output_device(saved.audio.output_device.clone());
    state.audio.set_normalize(saved.audio.normalize_volume);
    state
        .discord
        .set_enabled(saved.integrations.discord_rpc_enabled);
    state
        .discord
        .set_client_id(saved.integrations.discord_client_id.clone());
    sync_global_shortcuts(&app, saved.integrations.global_hotkeys_enabled);
    apply_main_zoom(&app);
    app.emit("settings-updated", &saved)
        .map_err(|e| format!("Failed to emit settings-updated: {e}"))?;
    Ok(saved)
}

#[tauri::command]
fn list_providers(state: State<'_, AppState>) -> Vec<ProviderInfo> {
    state.providers.list_info()
}

#[tauri::command]
async fn yandex_start_oauth(app: AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("yandex-oauth") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
        return Ok(());
    }

    let oauth_url = Url::parse(YANDEX_OAUTH_URL).map_err(|e| e.to_string())?;
    let handled = Arc::new(AtomicBool::new(false));
    let handled_nav = handled.clone();
    let handled_load = handled.clone();
    let handled_close = handled.clone();

    let app_handle = app.clone();
    let app_handle_load = app.clone();
    let app_handle_close = app.clone();

    let oauth_window =
        WebviewWindowBuilder::new(&app, "yandex-oauth", WebviewUrl::External(oauth_url))
            .title("Вход в Яндекс Музыку")
            .inner_size(480.0, 680.0)
            .resizable(true)
            .on_navigation(move |url| {
                if let Some(token) = extract_token_from_url(url) {
                    if !handled_nav.swap(true, Ordering::SeqCst) {
                        complete_oauth(app_handle.clone(), token);
                    }
                    return false;
                }
                true
            })
            .on_page_load(move |_window, payload| {
                if let Some(token) = extract_token_from_url(payload.url()) {
                    if !handled_load.swap(true, Ordering::SeqCst) {
                        complete_oauth(app_handle_load.clone(), token);
                    }
                }
            })
            .build()
            .map_err(|e| format!("Failed to open OAuth window: {e}"))?;

    oauth_window.on_window_event(move |event| {
        if matches!(event, WindowEvent::Destroyed) && !handled_close.load(Ordering::SeqCst) {
            let _ = app_handle_close.emit("auth-cancelled", ());
        }
    });

    Ok(())
}

#[tauri::command]
async fn yandex_login_with_token(
    app: AppHandle,
    state: State<'_, AppState>,
    token: String,
) -> Result<AccountInfo, String> {
    let account = state
        .yandex
        .login_with_token(token.clone())
        .await
        .map_err(String::from)?;
    state.auth.set_token("yandex", token.trim().to_string())?;
    let _ = app.emit("auth-updated", &account);
    Ok(account)
}

#[tauri::command]
async fn yandex_logout(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    state.yandex.logout().await;
    state.auth.remove_token("yandex")?;
    let _ = app.emit("auth-updated", Option::<AccountInfo>::None);
    Ok(())
}

#[tauri::command]
async fn yandex_get_account(state: State<'_, AppState>) -> Result<Option<AccountInfo>, String> {
    Ok(state.yandex.get_account().await)
}

#[tauri::command]
async fn yandex_get_liked_tracks(state: State<'_, AppState>) -> Result<Vec<Track>, String> {
    let hide = state.config.get().content.hide_podcasts_and_audiobooks;
    let tracks = state.yandex.get_liked_tracks().await.map_err(String::from)?;
    Ok(ProviderRegistry::filter_tracks(tracks, hide))
}

#[tauri::command]
async fn yandex_toggle_like(
    state: State<'_, AppState>,
    track_id: String,
    liked: bool,
) -> Result<(), String> {
    state
        .yandex
        .toggle_like(&track_id, liked)
        .await
        .map_err(String::from)
}

#[tauri::command]
async fn yandex_get_playlists(state: State<'_, AppState>) -> Result<Vec<Playlist>, String> {
    state.yandex.get_playlists().await.map_err(String::from)
}

#[tauri::command]
async fn yandex_get_playlist_tracks(
    state: State<'_, AppState>,
    playlist_id: String,
) -> Result<Vec<Track>, String> {
    let hide = state.config.get().content.hide_podcasts_and_audiobooks;
    let tracks = state
        .yandex
        .get_playlist_tracks(&playlist_id)
        .await
        .map_err(String::from)?;
    Ok(ProviderRegistry::filter_tracks(tracks, hide))
}

#[tauri::command]
async fn yandex_get_liked_albums(state: State<'_, AppState>) -> Result<Vec<Album>, String> {
    let hide = state.config.get().content.hide_podcasts_and_audiobooks;
    let albums = state.yandex.get_liked_albums().await.map_err(String::from)?;
    Ok(ProviderRegistry::filter_albums(albums, hide))
}

#[tauri::command]
async fn yandex_get_album_tracks(
    state: State<'_, AppState>,
    album_id: String,
) -> Result<AlbumDetails, String> {
    let hide = state.config.get().content.hide_podcasts_and_audiobooks;
    let mut details = state
        .yandex
        .get_album_tracks(&album_id)
        .await
        .map_err(String::from)?;
    details.tracks = ProviderRegistry::filter_tracks(details.tracks, hide);
    Ok(details)
}

#[tauri::command]
async fn yandex_get_liked_artists(state: State<'_, AppState>) -> Result<Vec<Artist>, String> {
    state.yandex.get_liked_artists().await.map_err(String::from)
}

#[tauri::command]
async fn yandex_search(
    state: State<'_, AppState>,
    query: String,
) -> Result<SearchResult, String> {
    let hide = state.config.get().content.hide_podcasts_and_audiobooks;
    let res = state.yandex.search(&query).await.map_err(String::from)?;
    Ok(ProviderRegistry::filter_search(res, hide))
}

#[tauri::command]
async fn yandex_wave_tracks(
    state: State<'_, AppState>,
    settings: WaveSettings,
    last_track_id: Option<String>,
    apply_settings: Option<bool>,
    station: Option<String>,
) -> Result<WaveSession, String> {
    let hide = state.config.get().content.hide_podcasts_and_audiobooks;
    let mut session = state
        .yandex
        .wave_get_tracks(
            settings,
            last_track_id.as_deref(),
            apply_settings.unwrap_or(false),
            station.as_deref(),
        )
        .await
        .map_err(String::from)?;
    session.tracks = ProviderRegistry::filter_tracks(session.tracks, hide);
    Ok(session)
}

#[tauri::command]
async fn yandex_playlist_create(
    state: State<'_, AppState>,
    title: String,
) -> Result<Playlist, String> {
    state
        .yandex
        .playlist_create(&title)
        .await
        .map_err(String::from)
}

#[tauri::command]
async fn yandex_playlist_add_track(
    state: State<'_, AppState>,
    playlist_id: String,
    track_id: String,
    album_id: Option<String>,
) -> Result<(), String> {
    state
        .yandex
        .playlist_add_track(&playlist_id, &track_id, album_id.as_deref())
        .await
        .map_err(String::from)
}

#[tauri::command]
async fn yandex_playlist_remove_track(
    state: State<'_, AppState>,
    playlist_id: String,
    track_id: String,
) -> Result<(), String> {
    state
        .yandex
        .playlist_remove_track(&playlist_id, &track_id)
        .await
        .map_err(String::from)
}

#[tauri::command]
async fn yandex_get_artist_details(
    state: State<'_, AppState>,
    artist_id: String,
) -> Result<ArtistDetails, String> {
    let hide = state.config.get().content.hide_podcasts_and_audiobooks;
    let mut details = state
        .yandex
        .get_artist_details(&artist_id)
        .await
        .map_err(String::from)?;
    details.tracks = ProviderRegistry::filter_tracks(details.tracks, hide);
    details.albums = ProviderRegistry::filter_albums(details.albums, hide);
    Ok(details)
}

#[tauri::command]
async fn yandex_get_label_details(
    state: State<'_, AppState>,
    label_id: String,
    label_name: Option<String>,
) -> Result<LabelDetails, String> {
    let hide = state.config.get().content.hide_podcasts_and_audiobooks;
    let mut details = state
        .yandex
        .get_label_details(&label_id, label_name.as_deref())
        .await
        .map_err(String::from)?;
    details.albums = ProviderRegistry::filter_albums(details.albums, hide);
    Ok(details)
}

#[tauri::command]
async fn yandex_playlist_rename(
    state: State<'_, AppState>,
    playlist_id: String,
    title: String,
) -> Result<Playlist, String> {
    state
        .yandex
        .playlist_rename(&playlist_id, &title)
        .await
        .map_err(String::from)
}

#[tauri::command]
async fn yandex_playlist_delete(
    state: State<'_, AppState>,
    playlist_id: String,
) -> Result<(), String> {
    state
        .yandex
        .playlist_delete(&playlist_id)
        .await
        .map_err(String::from)
}

#[tauri::command]
async fn yandex_playlist_set_visibility(
    state: State<'_, AppState>,
    playlist_id: String,
    visibility: String,
) -> Result<Playlist, String> {
    state
        .yandex
        .playlist_set_visibility(&playlist_id, &visibility)
        .await
        .map_err(String::from)
}

#[tauri::command]
async fn yandex_playlist_move_track(
    state: State<'_, AppState>,
    playlist_id: String,
    from_index: usize,
    to_index: usize,
) -> Result<(), String> {
    state
        .yandex
        .playlist_move_track(&playlist_id, from_index, to_index)
        .await
        .map_err(String::from)
}

#[tauri::command]
fn downloads_list(state: State<'_, AppState>) -> Vec<DownloadedTrack> {
    state.downloads.list()
}

async fn resolve_track_stream(
    state: &AppState,
    track_id: &str,
    quality: AudioQuality,
) -> Result<StreamSource, String> {
    if track_id.starts_with("yt:") {
        state
            .youtube
            .get_track_stream(track_id, quality)
            .await
            .map_err(String::from)
    } else if track_id.starts_with("sc:") {
        state
            .soundcloud
            .get_track_stream(track_id, quality)
            .await
            .map_err(String::from)
    } else {
        state
            .yandex
            .get_track_stream(track_id, quality)
            .await
            .map_err(String::from)
    }
}

#[tauri::command]
async fn provider_search(
    state: State<'_, AppState>,
    provider_id: String,
    query: String,
) -> Result<SearchResult, String> {
    let hide = state.config.get().content.hide_podcasts_and_audiobooks;
    let res = match provider_id.as_str() {
        "youtube" => state.youtube.search(&query).await.map_err(String::from)?,
        "soundcloud" => state.soundcloud.search(&query).await.map_err(String::from)?,
        _ => state.yandex.search(&query).await.map_err(String::from)?,
    };
    Ok(ProviderRegistry::filter_search(res, hide))
}

#[tauri::command]
fn external_get_liked_tracks(state: State<'_, AppState>) -> Vec<Track> {
    state.external_likes.list()
}

#[tauri::command]
fn external_toggle_like(
    state: State<'_, AppState>,
    track: Track,
    liked: bool,
) -> Result<(), String> {
    state.external_likes.toggle(track, liked)
}

const YT_VR_UA: &str = "com.google.android.apps.youtube.vr.oculus/1.61.48 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip";

async fn download_stream_to_file(
    http: &reqwest::Client,
    stream: &StreamSource,
    dest_path: &std::path::Path,
) -> Result<String, String> {
    use std::io::Write;

    if stream.codec == "mp3-hls" || stream.url.contains(".m3u8") {
        let m3u8 = http
            .get(&stream.url)
            .send()
            .await
            .map_err(|e| format!("Ошибка загрузки плейлиста HLS: {e}"))?
            .text()
            .await
            .map_err(|e| format!("Ошибка чтения плейлиста HLS: {e}"))?;

        let mut file = std::fs::File::create(dest_path)
            .map_err(|e| format!("Ошибка создания аудиофайла: {e}"))?;

        let mut count = 0usize;
        for line in m3u8.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let seg = http
                .get(trimmed)
                .send()
                .await
                .map_err(|e| format!("Ошибка загрузки сегмента HLS: {e}"))?;
            if !seg.status().is_success() {
                return Err(format!("Ошибка сегмента HLS: HTTP {}", seg.status()));
            }
            let bytes = seg
                .bytes()
                .await
                .map_err(|e| format!("Ошибка чтения сегмента HLS: {e}"))?;
            file.write_all(&bytes)
                .map_err(|e| format!("Ошибка записи сегмента HLS: {e}"))?;
            count += 1;
        }
        if count == 0 {
            return Err("HLS-плейлист пуст".to_string());
        }
        return Ok("mp3".to_string());
    }

    let mut req = http.get(&stream.url);
    if stream.url.contains("googlevideo.com") {
        req = req.header("User-Agent", YT_VR_UA);
    }
    let mut resp = req
        .send()
        .await
        .map_err(|e| format!("Ошибка загрузки аудиопотока: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Ошибка загрузки аудио: HTTP {}", resp.status()));
    }

    let mut file = std::fs::File::create(dest_path)
        .map_err(|e| format!("Ошибка создания файла кеша: {e}"))?;
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| format!("Ошибка чтения аудиопотока: {e}"))?
    {
        file.write_all(&chunk)
            .map_err(|e| format!("Ошибка записи аудиофайла: {e}"))?;
    }
    Ok(stream.codec.clone())
}

#[tauri::command]
async fn downloads_save_track(
    state: State<'_, AppState>,
    track: Track,
) -> Result<DownloadedTrack, String> {
    let quality = state.config.get().content.audio_quality;
    let stream = resolve_track_stream(&state, &track.id, quality).await?;

    let final_codec = if stream.codec == "mp3-hls" {
        "mp3".to_string()
    } else {
        stream.codec.clone()
    };
    let tmp_path = std::env::temp_dir().join(format!(
        "avero_dl_{}_{}.{}",
        std::process::id(),
        track
            .id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect::<String>(),
        final_codec
    ));
    let actual_codec = download_stream_to_file(&state.http, &stream, &tmp_path).await?;
    let bytes = std::fs::read(&tmp_path)
        .map_err(|e| format!("Ошибка чтения загруженного файла: {e}"))?;
    let _ = std::fs::remove_file(&tmp_path);

    let cover_bytes = match track.cover_url.as_deref() {
        Some(url) if !url.is_empty() => match state.http.get(url).send().await {
            Ok(r) if r.status().is_success() => r.bytes().await.ok().map(|b| b.to_vec()),
            _ => None,
        },
        _ => None,
    };

    state
        .downloads
        .save(track, &bytes, &actual_codec, cover_bytes.as_deref())
}

#[tauri::command]
fn downloads_remove_track(state: State<'_, AppState>, track_id: String) -> Result<(), String> {
    state.downloads.remove(&track_id)
}

#[tauri::command]
fn cache_stats(state: State<'_, AppState>) -> CacheStats {
    let limit_mb = state.config.get().content.cache_limit_mb;
    state.cache.stats(limit_mb)
}

#[tauri::command]
fn cache_clear(state: State<'_, AppState>) -> Result<(), String> {
    state.cache.clear()
}

#[tauri::command]
async fn yandex_wave_feedback(
    state: State<'_, AppState>,
    batch_id: String,
    feedback_type: String,
    track_id: Option<String>,
    total_played_seconds: Option<f64>,
    station: Option<String>,
) -> Result<(), String> {
    state
        .yandex
        .wave_send_feedback(
            &batch_id,
            &feedback_type,
            track_id.as_deref(),
            total_played_seconds,
            station.as_deref(),
        )
        .await
        .map_err(String::from)
}

#[tauri::command]
async fn yandex_get_lyrics(
    state: State<'_, AppState>,
    track_id: String,
) -> Result<Option<Lyrics>, String> {
    state
        .yandex
        .get_lyrics(&track_id)
        .await
        .map_err(String::from)
}

#[tauri::command]
async fn yandex_get_stream_info(
    state: State<'_, AppState>,
    track_id: String,
) -> Result<StreamSource, String> {
    let quality = state.config.get().content.audio_quality;
    state
        .yandex
        .get_track_stream(&track_id, quality)
        .await
        .map_err(String::from)
}

#[tauri::command]
async fn audio_play_track(
    state: State<'_, AppState>,
    track_id: String,
    duration_ms: u64,
) -> Result<StreamSource, String> {
    let content = state.config.get().content;
    let quality = content.audio_quality;

    if let Some((path, codec)) = state.downloads.get_file_path(&track_id) {
        state
            .audio
            .play_file(path, Some(codec.clone()), track_id, duration_ms);
        return Ok(StreamSource {
            url: "local".to_string(),
            quality,
            codec,
            bitrate_kbps: None,
        });
    }

    if let Some((path, codec)) = state.cache.get_file_path(&track_id) {
        state
            .audio
            .play_file(path, Some(codec.clone()), track_id, duration_ms);
        return Ok(StreamSource {
            url: "cache".to_string(),
            quality,
            codec,
            bitrate_kbps: None,
        });
    }

    let stream = resolve_track_stream(&state, &track_id, quality).await?;
    let initial_codec = if stream.codec == "mp3-hls" {
        "mp3"
    } else {
        stream.codec.as_str()
    };

    let dest_path = state.cache.put_stream_path(&track_id, initial_codec);
    let final_codec = download_stream_to_file(&state.http, &stream, &dest_path).await?;

    state.cache.register_file(
        &track_id,
        dest_path.clone(),
        &final_codec,
        content.cache_limit_mb,
    );

    state
        .audio
        .play_file(dest_path, Some(final_codec.clone()), track_id, duration_ms);
    Ok(StreamSource {
        codec: final_codec,
        ..stream
    })
}

#[tauri::command]
fn audio_pause(state: State<'_, AppState>) {
    state.audio.pause();
}

#[tauri::command]
fn audio_resume(state: State<'_, AppState>) {
    state.audio.resume();
}

#[tauri::command]
fn audio_stop(state: State<'_, AppState>) {
    state.audio.stop();
}

#[tauri::command]
fn audio_seek(state: State<'_, AppState>, position_ms: u64) {
    state.audio.seek(position_ms);
}

#[tauri::command]
fn audio_set_volume(state: State<'_, AppState>, volume: f32) {
    state.audio.set_volume(volume);
}

#[tauri::command]
fn audio_set_eq(state: State<'_, AppState>, enabled: bool, preamp_db: f32, bands: [f32; 10]) {
    state.audio.set_eq(enabled, preamp_db, bands);
}

#[tauri::command]
fn audio_set_device(state: State<'_, AppState>, device_name: Option<String>) {
    state.audio.set_output_device(device_name);
}

#[tauri::command]
fn audio_list_devices() -> Vec<String> {
    list_output_devices()
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn integrations_update_track(
    state: State<'_, AppState>,
    track_id: Option<String>,
    title: String,
    artist: String,
    album: Option<String>,
    cover_url: Option<String>,
    liked: Option<bool>,
    duration_ms: u64,
    position_ms: u64,
    volume: Option<f32>,
    playing: bool,
) {
    state.smtc.update_track(
        title.clone(),
        artist.clone(),
        album.clone(),
        cover_url.clone(),
        duration_ms,
        position_ms,
        playing,
    );
    state.discord.update_track(
        title.clone(),
        artist.clone(),
        album.clone(),
        cover_url.clone(),
        duration_ms,
        position_ms,
        playing,
    );
    state.bridge.update_state(
        track_id.unwrap_or_default(),
        title,
        artist,
        album,
        cover_url,
        liked.unwrap_or(false),
        duration_ms,
        position_ms,
        volume.unwrap_or(0.72),
        playing,
    );
}

#[tauri::command]
fn integrations_clear_track(state: State<'_, AppState>) {
    state.smtc.clear();
    state.discord.clear();
    state.bridge.clear();
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct UpdateInfo {
    current_version: String,
    latest_version: String,
    has_update: bool,
    release_url: String,
    download_url: Option<String>,
    notes: Option<String>,
}

fn parse_semver(raw: &str) -> (u64, u64, u64) {
    let cleaned = raw.trim().trim_start_matches(['v', 'V']);
    let base = cleaned.split('-').next().unwrap_or(cleaned);
    let mut parts = base.split('.');
    let major = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let minor = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let patch = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    (major, minor, patch)
}

#[tauri::command]
async fn check_for_updates(state: State<'_, AppState>) -> Result<UpdateInfo, String> {
    const REPO_API: &str = "https://api.github.com/repos/pinesjopa-prog/AveroMusic/releases/latest";
    const FALLBACK_URL: &str = "https://github.com/pinesjopa-prog/AveroMusic/releases/latest";

    let current = env!("CARGO_PKG_VERSION").to_string();
    let resp = state
        .http
        .get(REPO_API)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("Не удалось проверить обновления: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("GitHub API вернул HTTP {}", resp.status()));
    }

    let json: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("Ошибка чтения ответа GitHub: {e}"))?;

    let tag = json["tag_name"].as_str().unwrap_or(&current);
    let latest_version = tag.trim().trim_start_matches(['v', 'V']).to_string();
    let has_update = parse_semver(&latest_version) > parse_semver(&current);
    let release_url = json["html_url"]
        .as_str()
        .unwrap_or(FALLBACK_URL)
        .to_string();

    let download_url = json["assets"].as_array().and_then(|assets| {
        assets.iter().find_map(|asset| {
            let name = asset["name"].as_str()?;
            if name.to_ascii_lowercase().ends_with(".exe") {
                asset["browser_download_url"].as_str().map(|s| s.to_string())
            } else {
                None
            }
        })
    });

    let notes = json["body"].as_str().map(|s| s.to_string());

    Ok(UpdateInfo {
        current_version: current,
        latest_version,
        has_update,
        release_url,
        download_url,
        notes,
    })
}

#[tauri::command]
fn open_release_url(url: String) -> Result<(), String> {
    const ALLOWED_PREFIX: &str = "https://github.com/pinesjopa-prog/AveroMusic/";
    if !url.starts_with(ALLOWED_PREFIX) {
        return Err("Недопустимый URL релиза".to_string());
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", &url])
            .spawn()
            .map_err(|e| format!("Не удалось открыть ссылку: {e}"))?;
    }
    Ok(())
}

#[tauri::command]
fn discord_get_status(state: State<'_, AppState>) -> String {
    state.discord.status()
}

#[tauri::command]
async fn extract_cover_accent(state: State<'_, AppState>, url: String) -> Result<Option<String>, String> {
    if url.trim().is_empty() {
        return Ok(None);
    }
    let Ok(resp) = state.http.get(&url).send().await else {
        return Ok(None);
    };
    if !resp.status().is_success() {
        return Ok(None);
    }
    let Ok(bytes) = resp.bytes().await else {
        return Ok(None);
    };
    let Ok(img) = image::load_from_memory(&bytes) else {
        return Ok(None);
    };
    let rgb = img.to_rgb8();
    let (w, h) = rgb.dimensions();
    if w == 0 || h == 0 {
        return Ok(None);
    }

    let step = ((w.max(h) / 48).max(1)) as usize;
    let mut best_score = 0.0_f32;
    let mut best_hsl: Option<(f32, f32, f32)> = None;

    for y in (0..h as usize).step_by(step) {
        for x in (0..w as usize).step_by(step) {
            let p = rgb.get_pixel(x as u32, y as u32);
            let (hue, sat, lit) = rgb_to_hsl(p[0], p[1], p[2]);
            if lit < 0.15 || lit > 0.88 || sat < 0.18 {
                continue;
            }
            let score = sat * (1.0 - (lit - 0.5).abs());
            if score > best_score {
                best_score = score;
                best_hsl = Some((hue, sat, lit));
            }
        }
    }

    let Some((hue, sat, lit)) = best_hsl else {
        return Ok(None);
    };
    let (r, g, b) = hsl_to_rgb(hue, sat.clamp(0.45, 0.82), lit.clamp(0.48, 0.60));
    Ok(Some(format!("#{r:02x}{g:02x}{b:02x}")))
}

fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let r = r as f32 / 255.0;
    let g = g as f32 / 255.0;
    let b = b as f32 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) * 0.5;
    if (max - min).abs() < f32::EPSILON {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if (max - r).abs() < f32::EPSILON {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if (max - g).abs() < f32::EPSILON {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h / 6.0, s, l)
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (u8, u8, u8) {
    let hue2rgb = |p: f32, q: f32, mut t: f32| -> f32 {
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    if s.abs() < f32::EPSILON {
        let v = (l * 255.0).round() as u8;
        return (v, v, v);
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let r = (hue2rgb(p, q, h + 1.0 / 3.0) * 255.0).round() as u8;
    let g = (hue2rgb(p, q, h) * 255.0).round() as u8;
    let b = (hue2rgb(p, q, h - 1.0 / 3.0) * 255.0).round() as u8;
    (r, g, b)
}

#[tauri::command]
fn set_mini_player(app: AppHandle, enabled: bool) -> Result<(), String> {
    let Some(window) = app.get_webview_window("main") else {
        return Err("Главное окно не найдено".to_string());
    };
    if enabled {
        let _ = window.set_min_size(Some(LogicalSize::new(340.0, 108.0)));
        let _ = window.set_size(LogicalSize::new(380.0, 118.0));
        let _ = window.set_resizable(false);
        let _ = window.set_always_on_top(true);
        let _ = window.set_zoom(1.0);
    } else {
        let _ = window.set_always_on_top(false);
        let _ = window.set_resizable(true);
        let _ = window.set_min_size(Some(LogicalSize::new(880.0, 560.0)));
        let _ = window.set_size(LogicalSize::new(1180.0, 760.0));
        apply_main_zoom(&app);
    }
    Ok(())
}

#[tauri::command]
fn window_minimize(app: AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.minimize();
    }
}

#[tauri::command]
fn window_toggle_maximize(app: AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        if window.is_maximized().unwrap_or(false) {
            let _ = window.unmaximize();
        } else {
            let _ = window.maximize();
        }
    }
}

#[tauri::command]
fn window_close(app: AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.close();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.show();
                let _ = win.unminimize();
                let _ = win.set_focus();
            }
        }))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(|app| {
            let config_dir = app
                .path()
                .app_config_dir()
                .unwrap_or_else(|_| std::path::PathBuf::from("."));

            let config = ConfigManager::load_or_default(config_dir.join("settings.json"));
            let initial_cfg = config.get();
            let initial_audio = initial_cfg.audio;
            let initial_integrations = initial_cfg.integrations;
            let auth = Arc::new(AuthStore::load(config_dir.join("auth.json")));
            let yandex = Arc::new(YandexProvider::new());
            let youtube = Arc::new(YoutubeProvider::new());
            let soundcloud = Arc::new(SoundcloudProvider::new());
            let providers = ProviderRegistry::new(vec![
                yandex.clone(),
                youtube.clone(),
                soundcloud.clone(),
            ]);
            let audio = Arc::new(AudioEngine::new(app.handle().clone()));
            audio.set_eq(
                initial_audio.eq_enabled,
                initial_audio.preamp_db,
                initial_audio.eq_bands,
            );
            audio.set_output_device(initial_audio.output_device);
            audio.set_normalize(initial_audio.normalize_volume);
            let data_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| config_dir.clone());
            let downloads = Arc::new(DownloadManager::load(data_dir.join("downloads")));
            let cache = Arc::new(CacheManager::load(data_dir.join("cache")));
            let external_likes =
                Arc::new(ExternalLikesStore::load(data_dir.join("external_likes.json")));
            let http = reqwest::Client::builder()
                .user_agent(concat!("AveroMusic/", env!("CARGO_PKG_VERSION")))
                .build()
                .unwrap_or_default();

            let hwnd_raw = app
                .get_webview_window("main")
                .and_then(|w| w.hwnd().ok())
                .map(|h| h.0 as isize);
            let smtc = Arc::new(SmtcManager::new(app.handle().clone(), hwnd_raw));
            let discord = Arc::new(DiscordRpcManager::new(
                initial_integrations.discord_client_id,
                initial_integrations.discord_rpc_enabled,
            ));
            let bridge = Arc::new(MusicBridgeManager::start(app.handle().clone()));

            app.manage(AppState {
                config,
                auth: auth.clone(),
                yandex: yandex.clone(),
                youtube,
                soundcloud,
                external_likes,
                providers,
                audio,
                downloads,
                cache,
                smtc,
                discord,
                bridge,
                http,
                last_zoom: Mutex::new(-1.0),
            });

            // System tray
            let show_item = MenuItem::with_id(app, "show", "Показать Avero Music", true, None::<&str>)?;
            let pp_item = MenuItem::with_id(app, "play_pause", "Пауза / Воспроизвести", true, None::<&str>)?;
            let next_item = MenuItem::with_id(app, "next", "Следующий трек", true, None::<&str>)?;
            let prev_item = MenuItem::with_id(app, "prev", "Предыдущий трек", true, None::<&str>)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let quit_item = MenuItem::with_id(app, "quit", "Выход", true, None::<&str>)?;
            let tray_menu = Menu::with_items(
                app,
                &[&show_item, &pp_item, &next_item, &prev_item, &sep, &quit_item],
            )?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&tray_menu)
                .tooltip("Avero Music")
                .on_menu_event(|app_handle, event| match event.id().as_ref() {
                    "show" => {
                        if let Some(win) = app_handle.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.unminimize();
                            let _ = win.set_focus();
                        }
                    }
                    "play_pause" => {
                        let _ = app_handle.emit("media-control", "play-pause");
                    }
                    "next" => {
                        let _ = app_handle.emit("media-control", "next");
                    }
                    "prev" => {
                        let _ = app_handle.emit("media-control", "prev");
                    }
                    "quit" => {
                        app_handle.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app_handle = tray.app_handle();
                        if let Some(win) = app_handle.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.unminimize();
                            let _ = win.set_focus();
                        }
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            let _ = tray_builder.build(app);

            // Global shortcuts
            sync_global_shortcuts(app.handle(), initial_integrations.global_hotkeys_enabled);

            apply_main_zoom(app.handle());
            if let Some(main_window) = app.get_webview_window("main") {
                let handle = app.handle().clone();
                let win_clone = main_window.clone();
                main_window.on_window_event(move |event| match event {
                    WindowEvent::Resized(_) => apply_main_zoom(&handle),
                    WindowEvent::CloseRequested { api, .. } => {
                        let minimize = handle
                            .state::<AppState>()
                            .config
                            .get()
                            .integrations
                            .minimize_to_tray;
                        if minimize {
                            api.prevent_close();
                            let _ = win_clone.hide();
                        }
                    }
                    _ => {}
                });
            }

            if let Some(saved_token) = auth.get_token("yandex") {
                let handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    if let Ok(account) = yandex.login_with_token(saved_token).await {
                        let _ = handle.emit("auth-updated", &account);
                    }
                });
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            update_settings,
            reset_settings,
            list_providers,
            yandex_start_oauth,
            yandex_login_with_token,
            yandex_logout,
            yandex_get_account,
            yandex_get_liked_tracks,
            yandex_toggle_like,
            yandex_get_playlists,
            yandex_get_playlist_tracks,
            yandex_get_liked_albums,
            yandex_get_album_tracks,
            yandex_get_liked_artists,
            yandex_search,
            provider_search,
            external_get_liked_tracks,
            external_toggle_like,
            yandex_wave_tracks,
            yandex_wave_feedback,
            yandex_playlist_create,
            yandex_playlist_add_track,
            yandex_playlist_remove_track,
            yandex_get_artist_details,
            yandex_get_label_details,
            yandex_playlist_rename,
            yandex_playlist_delete,
            yandex_playlist_set_visibility,
            yandex_playlist_move_track,
            yandex_get_lyrics,
            yandex_get_stream_info,
            downloads_list,
            downloads_save_track,
            downloads_remove_track,
            cache_stats,
            cache_clear,
            audio_play_track,
            audio_pause,
            audio_resume,
            audio_stop,
            audio_seek,
            audio_set_volume,
            audio_set_eq,
            audio_set_device,
            audio_list_devices,
            integrations_update_track,
            integrations_clear_track,
            check_for_updates,
            open_release_url,
            discord_get_status,
            extract_cover_accent,
            set_mini_player,
            window_minimize,
            window_toggle_maximize,
            window_close
        ])
        .run(tauri::generate_context!())
        .expect("error while running Avero Music");
}
