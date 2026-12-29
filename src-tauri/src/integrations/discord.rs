use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use discord_rich_presence::{activity, DiscordIpc, DiscordIpcClient};

enum DiscordCommand {
    SetEnabled(bool),
    SetClientId(String),
    Update {
        title: String,
        artist: String,
        album: Option<String>,
        cover_url: Option<String>,
        duration_ms: u64,
        position_ms: u64,
        playing: bool,
    },
    Clear,
}

pub struct DiscordRpcManager {
    tx: Sender<DiscordCommand>,
}

impl DiscordRpcManager {
    pub fn new(initial_client_id: String, initial_enabled: bool) -> Self {
        let (tx, rx) = mpsc::channel::<DiscordCommand>();
        thread::Builder::new()
            .name("avero-discord".to_string())
            .spawn(move || {
                let mut client_id = initial_client_id;
                let mut enabled = initial_enabled;
                let mut client: Option<DiscordIpcClient> = None;

                while let Ok(cmd) = rx.recv() {
                    match cmd {
                        DiscordCommand::SetEnabled(val) => {
                            enabled = val;
                            if !enabled {
                                if let Some(c) = client.as_mut() {
                                    let _ = c.clear_activity();
                                }
                            }
                        }
                        DiscordCommand::SetClientId(next_id) => {
                            if next_id != client_id {
                                if let Some(mut c) = client.take() {
                                    let _ = c.close();
                                }
                                client_id = next_id;
                            }
                        }
                        DiscordCommand::Update {
                            title,
                            artist,
                            album,
                            cover_url,
                            duration_ms,
                            position_ms,
                            playing,
                        } => {
                            if !enabled || client_id.trim().is_empty() {
                                continue;
                            }
                            if client.is_none() {
                                if let Ok(mut c) = DiscordIpcClient::new(client_id.trim()) {
                                    if c.connect().is_ok() {
                                        client = Some(c);
                                    }
                                }
                            }
                            let Some(c) = client.as_mut() else {
                                continue;
                            };

                            if !playing {
                                let _ = c.clear_activity();
                                continue;
                            }

                            let now = SystemTime::now()
                                .duration_since(UNIX_EPOCH)
                                .map(|d| d.as_secs() as i64)
                                .unwrap_or(0);
                            let start_ts = now - (position_ms / 1000) as i64;
                            let end_ts = if duration_ms > 0 {
                                Some(start_ts + (duration_ms / 1000) as i64)
                            } else {
                                None
                            };

                            let mut act = activity::Activity::new()
                                .details(&title)
                                .state(&artist)
                                .activity_type(activity::ActivityType::Listening);

                            if let Some(end) = end_ts {
                                act = act.timestamps(
                                    activity::Timestamps::new().start(start_ts).end(end),
                                );
                            }

                            if let Some(url) = cover_url.as_deref() {
                                let mut assets = activity::Assets::new().large_image(url);
                                if let Some(alb) = album.as_deref() {
                                    assets = assets.large_text(alb);
                                }
                                act = act.assets(assets);
                            }

                            if c.set_activity(act).is_err() {
                                let _ = c.close();
                                client = None;
                            }
                        }
                        DiscordCommand::Clear => {
                            if let Some(c) = client.as_mut() {
                                let _ = c.clear_activity();
                            }
                        }
                    }
                }
            })
            .expect("failed to spawn discord thread");

        Self { tx }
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
        let _ = self.tx.send(DiscordCommand::Update {
            title,
            artist,
            album,
            cover_url,
            duration_ms,
            position_ms,
            playing,
        });
    }

    pub fn clear(&self) {
        let _ = self.tx.send(DiscordCommand::Clear);
    }
}
