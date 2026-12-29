use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::Duration;

use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
};
use tauri::{AppHandle, Emitter};

enum SmtcCommand {
    UpdateTrack {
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

pub struct SmtcManager {
    tx: Sender<SmtcCommand>,
}

impl SmtcManager {
    pub fn new(app: AppHandle, hwnd_raw: Option<isize>) -> Self {
        let (tx, rx) = mpsc::channel::<SmtcCommand>();
        thread::Builder::new()
            .name("avero-smtc".to_string())
            .spawn(move || {
                let config = PlatformConfig {
                    dbus_name: "avero_music",
                    display_name: "Avero Music",
                    hwnd: hwnd_raw.map(|h| h as *mut std::ffi::c_void),
                };

                let Ok(mut controls) = MediaControls::new(config) else {
                    eprintln!("[avero-smtc] failed to create MediaControls");
                    return;
                };

                let app_handle = app.clone();
                let _ = controls.attach(move |event: MediaControlEvent| {
                    let action = match event {
                        MediaControlEvent::Play => Some("play"),
                        MediaControlEvent::Pause => Some("pause"),
                        MediaControlEvent::Toggle => Some("play-pause"),
                        MediaControlEvent::Next => Some("next"),
                        MediaControlEvent::Previous => Some("prev"),
                        MediaControlEvent::Stop => Some("stop"),
                        _ => None,
                    };
                    if let Some(act) = action {
                        let _ = app_handle.emit("media-control", act);
                    }
                });

                while let Ok(cmd) = rx.recv() {
                    match cmd {
                        SmtcCommand::UpdateTrack {
                            title,
                            artist,
                            album,
                            cover_url,
                            duration_ms,
                            position_ms,
                            playing,
                        } => {
                            let metadata = MediaMetadata {
                                title: Some(&title),
                                artist: Some(&artist),
                                album: album.as_deref(),
                                cover_url: cover_url.as_deref(),
                                duration: if duration_ms > 0 {
                                    Some(Duration::from_millis(duration_ms))
                                } else {
                                    None
                                },
                            };
                            let _ = controls.set_metadata(metadata);
                            let progress = Some(MediaPosition(Duration::from_millis(position_ms)));
                            let playback = if playing {
                                MediaPlayback::Playing { progress }
                            } else {
                                MediaPlayback::Paused { progress }
                            };
                            let _ = controls.set_playback(playback);
                        }
                        SmtcCommand::Clear => {
                            let _ = controls.set_playback(MediaPlayback::Stopped);
                        }
                    }
                }
            })
            .expect("failed to spawn smtc thread");

        Self { tx }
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
        let _ = self.tx.send(SmtcCommand::UpdateTrack {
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
        let _ = self.tx.send(SmtcCommand::Clear);
    }
}
