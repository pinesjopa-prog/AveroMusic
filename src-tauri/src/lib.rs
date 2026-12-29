pub mod audio;
pub mod auth;
pub mod cache;
pub mod config;
pub mod core;
pub mod downloads;
pub mod providers;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use url::Url;

use crate::audio::engine::{list_output_devices, AudioEngine};
use crate::auth::AuthStore;
use crate::cache::{CacheManager, CacheStats};
use crate::config::{AppSettings, ConfigManager};
use crate::core::models::{
    AccountInfo, Album, AlbumDetails, Artist, Lyrics, Playlist, ProviderInfo, SearchResult,
    StreamSource, Track, WaveSession, WaveSettings,
};
use crate::core::provider::{MusicProvider, ProviderRegistry};
use crate::downloads::{DownloadManager, DownloadedTrack};
use crate::providers::yandex::YandexProvider;

const YANDEX_OAUTH_URL: &str =
    "https://oauth.yandex.ru/authorize?response_type=token&client_id=23cabbbdc6cd418abb4b39c32c41195d";

pub struct AppState {
    pub config: ConfigManager,
    pub auth: Arc<AuthStore>,
    pub yandex: Arc<YandexProvider>,
    pub providers: ProviderRegistry,
    pub audio: Arc<AudioEngine>,
    pub downloads: Arc<DownloadManager>,
    pub cache: Arc<CacheManager>,
    pub http: reqwest::Client,
    pub last_zoom: Mutex<f64>,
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
) -> Result<WaveSession, String> {
    let hide = state.config.get().content.hide_podcasts_and_audiobooks;
    let mut session = state
        .yandex
        .wave_get_tracks(
            settings,
            last_track_id.as_deref(),
            apply_settings.unwrap_or(false),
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
fn downloads_list(state: State<'_, AppState>) -> Vec<DownloadedTrack> {
    state.downloads.list()
}

#[tauri::command]
async fn downloads_save_track(
    state: State<'_, AppState>,
    track: Track,
) -> Result<DownloadedTrack, String> {
    let quality = state.config.get().content.audio_quality;
    let stream = state
        .yandex
        .get_track_stream(&track.id, quality)
        .await
        .map_err(String::from)?;

    let resp = state
        .http
        .get(&stream.url)
        .send()
        .await
        .map_err(|e| format!("Ошибка загрузки трека: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Ошибка загрузки: HTTP {}", resp.status()));
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("Ошибка чтения файла: {e}"))?
        .to_vec();

    let cover_bytes = match track.cover_url.as_deref() {
        Some(url) if !url.is_empty() => match state.http.get(url).send().await {
            Ok(r) if r.status().is_success() => r.bytes().await.ok().map(|b| b.to_vec()),
            _ => None,
        },
        _ => None,
    };

    state
        .downloads
        .save(track, &bytes, &stream.codec, cover_bytes.as_deref())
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
) -> Result<(), String> {
    state
        .yandex
        .wave_send_feedback(
            &batch_id,
            &feedback_type,
            track_id.as_deref(),
            total_played_seconds,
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

    let stream = state
        .yandex
        .get_track_stream(&track_id, quality)
        .await
        .map_err(String::from)?;

    let mut resp = state
        .http
        .get(&stream.url)
        .send()
        .await
        .map_err(|e| format!("Ошибка загрузки аудиопотока: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Ошибка загрузки аудио: HTTP {}", resp.status()));
    }

    let dest_path = state.cache.put_stream_path(&track_id, &stream.codec);
    {
        use std::io::Write;
        let mut file = std::fs::File::create(&dest_path)
            .map_err(|e| format!("Ошибка создания файла кеша: {e}"))?;
        while let Some(chunk) = resp
            .chunk()
            .await
            .map_err(|e| format!("Ошибка чтения аудиопотока: {e}"))?
        {
            file.write_all(&chunk)
                .map_err(|e| format!("Ошибка записи аудиофайла: {e}"))?;
        }
    }

    state.cache.register_file(
        &track_id,
        dest_path.clone(),
        &stream.codec,
        content.cache_limit_mb,
    );

    state
        .audio
        .play_file(dest_path, Some(stream.codec.clone()), track_id, duration_ms);
    Ok(stream)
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let config_dir = app
                .path()
                .app_config_dir()
                .unwrap_or_else(|_| std::path::PathBuf::from("."));

            let config = ConfigManager::load_or_default(config_dir.join("settings.json"));
            let initial_audio = config.get().audio;
            let auth = Arc::new(AuthStore::load(config_dir.join("auth.json")));
            let yandex = Arc::new(YandexProvider::new());
            let providers = ProviderRegistry::new(vec![yandex.clone()]);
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
            let http = reqwest::Client::builder()
                .user_agent("AveroMusic/0.1.0")
                .build()
                .unwrap_or_default();

            app.manage(AppState {
                config,
                auth: auth.clone(),
                yandex: yandex.clone(),
                providers,
                audio,
                downloads,
                cache,
                http,
                last_zoom: Mutex::new(-1.0),
            });

            apply_main_zoom(app.handle());
            if let Some(main_window) = app.get_webview_window("main") {
                let handle = app.handle().clone();
                main_window.on_window_event(move |event| {
                    if matches!(event, WindowEvent::Resized(_)) {
                        apply_main_zoom(&handle);
                    }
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
            yandex_wave_tracks,
            yandex_wave_feedback,
            yandex_playlist_create,
            yandex_playlist_add_track,
            yandex_playlist_remove_track,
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
            audio_list_devices
        ])
        .run(tauri::generate_context!())
        .expect("error while running Avero Music");
}
