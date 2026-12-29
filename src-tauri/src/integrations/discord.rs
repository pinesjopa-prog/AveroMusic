use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use discord_rich_presence::{activity, DiscordIpc, DiscordIpcClient};

#[derive(Clone)]
struct TrackPayload {
    title: String,
    artist: String,
    album: Option<String>,
    cover_url: Option<String>,
    duration_ms: u64,
    position_ms: u64,
    playing: bool,
}

enum DiscordCommand {
    SetEnabled(bool),
    SetClientId(String),
    Update(TrackPayload),
    Clear,
}

pub struct DiscordRpcManager {
    tx: Sender<DiscordCommand>,
    status: Arc<Mutex<String>>,
}

fn clamp_discord_str(s: &str) -> String {
    let trimmed = s.trim();
    if trimmed.chars().count() < 2 {
        format!("{trimmed}  ")
    } else if trimmed.chars().count() > 128 {
        trimmed.chars().take(128).collect()
    } else {
        trimmed.to_string()
    }
}

fn set_status(status: &Arc<Mutex<String>>, text: impl Into<String>) {
    if let Ok(mut g) = status.lock() {
        *g = text.into();
    }
}

fn push_activity(
    client: &mut Option<DiscordIpcClient>,
    client_id: &str,
    enabled: bool,
    payload: &TrackPayload,
    status: &Arc<Mutex<String>>,
) {
    if !enabled {
        set_status(status, "Отключено");
        if let Some(c) = client.as_mut() {
            let _ = c.clear_activity();
        }
        return;
    }

    let id = client_id.trim();
    if id.is_empty() {
        set_status(status, "Не указан Application ID");
        return;
    }

    if client.is_none() {
        match DiscordIpcClient::new(id) {
            Ok(mut c) => match c.connect() {
                Ok(_) => {
                    client.replace(c);
                    set_status(status, "Подключено");
                }
                Err(e) => {
                    eprintln!("[avero-discord] connect error: {e}");
                    set_status(status, format!("Ошибка подключения: {e}"));
                    return;
                }
            },
            Err(e) => {
                eprintln!("[avero-discord] client init error: {e}");
                set_status(status, format!("Неверный Application ID: {e}"));
                return;
            }
        }
    }

    let Some(c) = client.as_mut() else {
        return;
    };

    if !payload.playing {
        let _ = c.clear_activity();
        set_status(status, "Подключено (пауза)");
        return;
    }

    let title = clamp_discord_str(&payload.title);
    let artist = clamp_discord_str(&payload.artist);

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let start_ts = now - (payload.position_ms / 1000) as i64;
    let end_ts = if payload.duration_ms > 0 {
        Some(start_ts + (payload.duration_ms / 1000) as i64)
    } else {
        None
    };

    let mut act = activity::Activity::new()
        .details(&title)
        .state(&artist)
        .activity_type(activity::ActivityType::Listening);

    if let Some(end) = end_ts {
        act = act.timestamps(activity::Timestamps::new().start(start_ts).end(end));
    }

    let album_text = payload.album.as_deref().map(clamp_discord_str);
    if let Some(url) = payload.cover_url.as_deref() {
        let mut assets = activity::Assets::new().large_image(url);
        if let Some(alb) = album_text.as_deref() {
            assets = assets.large_text(alb);
        }
        act = act.assets(assets);
    }

    match c.set_activity(act) {
        Ok(_) => set_status(status, "Подключено (активность обновляется)"),
        Err(e) => {
            eprintln!("[avero-discord] set_activity error: {e}");
            let _ = c.close();
            *client = None;
            set_status(status, format!("Ошибка отправки статуса: {e}"));
        }
    }
}

impl DiscordRpcManager {
    pub fn new(initial_client_id: String, initial_enabled: bool) -> Self {
        let (tx, rx) = mpsc::channel::<DiscordCommand>();
        let initial_status = if !initial_enabled {
            "Отключено"
        } else if initial_client_id.trim().is_empty() {
            "Не указан Application ID"
        } else {
            "Ожидание трека"
        };
        let status = Arc::new(Mutex::new(initial_status.to_string()));
        let status_thread = status.clone();

        thread::Builder::new()
            .name("avero-discord".to_string())
            .spawn(move || {
                let mut client_id = initial_client_id;
                let mut enabled = initial_enabled;
                let mut client: Option<DiscordIpcClient> = None;
                let mut last_track: Option<TrackPayload> = None;

                while let Ok(cmd) = rx.recv() {
                    match cmd {
                        DiscordCommand::SetEnabled(val) => {
                            enabled = val;
                            if !enabled {
                                if let Some(c) = client.as_mut() {
                                    let _ = c.clear_activity();
                                }
                                set_status(&status_thread, "Отключено");
                            } else if let Some(ref payload) = last_track {
                                push_activity(
                                    &mut client,
                                    &client_id,
                                    enabled,
                                    payload,
                                    &status_thread,
                                );
                            } else if client_id.trim().is_empty() {
                                set_status(&status_thread, "Не указан Application ID");
                            } else {
                                set_status(&status_thread, "Ожидание трека");
                            }
                        }
                        DiscordCommand::SetClientId(next_id) => {
                            if next_id != client_id {
                                if let Some(mut c) = client.take() {
                                    let _ = c.close();
                                }
                                client_id = next_id;
                                if let Some(ref payload) = last_track {
                                    push_activity(
                                        &mut client,
                                        &client_id,
                                        enabled,
                                        payload,
                                        &status_thread,
                                    );
                                } else if client_id.trim().is_empty() {
                                    set_status(&status_thread, "Не указан Application ID");
                                } else {
                                    set_status(&status_thread, "Ожидание трека");
                                }
                            }
                        }
                        DiscordCommand::Update(payload) => {
                            last_track = Some(payload.clone());
                            push_activity(
                                &mut client,
                                &client_id,
                                enabled,
                                &payload,
                                &status_thread,
                            );
                        }
                        DiscordCommand::Clear => {
                            last_track = None;
                            if let Some(c) = client.as_mut() {
                                let _ = c.clear_activity();
                            }
                        }
                    }
                }
            })
            .expect("failed to spawn discord thread");

        Self { tx, status }
    }

    pub fn status(&self) -> String {
        self.status
            .lock()
            .map(|g| g.clone())
            .unwrap_or_else(|_| "Неизвестно".to_string())
    }

    pub fn set_enabled(&self, enabled: bool) {
        let _ = self.tx.send(DiscordCommand::SetEnabled(enabled));
    }

    pub fn set_client_id(&self, client_id: String) {
        let _ = self.tx.send(DiscordCommand::SetClientId(client_id));
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_track(
        &self,
        title: String,
        artist: String,
        album: Option<String>,
        cover_url: Option<String>,
        duration_ms: u64,
        position_ms: u64,
        playing: bool,
    ) {
        let _ = self.tx.send(DiscordCommand::Update(TrackPayload {
            title,
            artist,
            album,
            cover_url,
            duration_ms,
            position_ms,
            playing,
        }));
    }

    pub fn clear(&self) {
        let _ = self.tx.send(DiscordCommand::Clear);
    }
}
