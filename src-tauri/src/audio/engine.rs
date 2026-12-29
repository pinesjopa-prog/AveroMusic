use std::collections::VecDeque;
use std::fs::File;
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use serde::Serialize;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatOptions, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::{Time, TimeBase};
use tauri::{AppHandle, Emitter};

use crate::audio::eq::Equalizer;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioProgressEvent {
    pub track_id: String,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub playing: bool,
}

enum AudioCommand {
    PlayFile {
        path: PathBuf,
        codec_hint: Option<String>,
        track_id: String,
        duration_ms: u64,
    },
    Pause,
    Resume,
    Stop,
    Seek(u64),
    SetVolume(f32),
    SetEq {
        enabled: bool,
        preamp_db: f32,
        bands: [f32; 10],
    },
    SetOutputDevice(Option<String>),
    SetNormalize(bool),
}

struct RingState {
    samples: VecDeque<f32>,
    paused: bool,
    volume: f32,
    played_frames: u64,
    eof: bool,
}

impl RingState {
    fn new() -> Self {
        Self {
            samples: VecDeque::with_capacity(48_000),
            paused: false,
            volume: 0.72,
            played_frames: 0,
            eof: false,
        }
    }
}

pub struct AudioEngine {
    tx: Sender<AudioCommand>,
}

impl AudioEngine {
    pub fn new(app: AppHandle) -> Self {
        let (tx, rx) = mpsc::channel::<AudioCommand>();
        thread::Builder::new()
            .name("avero-audio".to_string())
            .spawn(move || audio_thread_main(app, rx))
            .expect("failed to spawn audio thread");
        Self { tx }
    }

    pub fn play_file(
        &self,
        path: PathBuf,
        codec_hint: Option<String>,
        track_id: String,
        duration_ms: u64,
    ) {
        let _ = self.tx.send(AudioCommand::PlayFile {
            path,
            codec_hint,
            track_id,
            duration_ms,
        });
    }

    pub fn pause(&self) {
        let _ = self.tx.send(AudioCommand::Pause);
    }

    pub fn resume(&self) {
        let _ = self.tx.send(AudioCommand::Resume);
    }

    pub fn stop(&self) {
        let _ = self.tx.send(AudioCommand::Stop);
    }

    pub fn seek(&self, position_ms: u64) {
        let _ = self.tx.send(AudioCommand::Seek(position_ms));
    }

    pub fn set_volume(&self, volume: f32) {
        let _ = self.tx.send(AudioCommand::SetVolume(volume.clamp(0.0, 1.0)));
    }

    pub fn set_eq(&self, enabled: bool, preamp_db: f32, bands: [f32; 10]) {
        let _ = self.tx.send(AudioCommand::SetEq {
            enabled,
            preamp_db,
            bands,
        });
    }

    pub fn set_output_device(&self, device_name: Option<String>) {
        let _ = self.tx.send(AudioCommand::SetOutputDevice(device_name));
    }

    pub fn set_normalize(&self, normalize: bool) {
        let _ = self.tx.send(AudioCommand::SetNormalize(normalize));
    }
}

pub fn list_output_devices() -> Vec<String> {
    let host = cpal::default_host();
    let Ok(devices) = host.output_devices() else {
        return Vec::new();
    };
    devices.filter_map(|d| d.name().ok()).collect()
}

fn open_output_stream(
    preferred_name: Option<&str>,
    ring: Arc<Mutex<RingState>>,
) -> Result<(Stream, u32, usize), String> {
    let host = cpal::default_host();
    let device = preferred_name
        .and_then(|name| {
            host.output_devices()
                .ok()
                .and_then(|mut ds| ds.find(|d| d.name().ok().as_deref() == Some(name)))
        })
        .or_else(|| host.default_output_device())
        .ok_or_else(|| "Не найдено устройство вывода звука".to_string())?;

    let default_cfg = device
        .default_output_config()
        .map_err(|e| format!("Ошибка конфигурации аудио: {e}"))?;
    let sample_rate = default_cfg.sample_rate().0;
    let channels = default_cfg.channels() as usize;
    let sample_format = default_cfg.sample_format();
    let config: StreamConfig = default_cfg.into();

    let err_fn = |err| {
        eprintln!("[avero-audio] stream error: {err}");
    };

    let stream = match sample_format {
        SampleFormat::F32 => device.build_output_stream(
            &config,
            move |data: &mut [f32], _| {
                fill_f32(&ring, data, channels);
            },
            err_fn,
            None,
        ),
        SampleFormat::I16 => device.build_output_stream(
            &config,
            move |data: &mut [i16], _| {
                let mut tmp = vec![0.0_f32; data.len()];
                fill_f32(&ring, &mut tmp, channels);
                for (dst, s) in data.iter_mut().zip(tmp.iter()) {
                    *dst = (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                }
            },
            err_fn,
            None,
        ),
        SampleFormat::U16 => device.build_output_stream(
            &config,
            move |data: &mut [u16], _| {
                let mut tmp = vec![0.0_f32; data.len()];
                fill_f32(&ring, &mut tmp, channels);
                for (dst, s) in data.iter_mut().zip(tmp.iter()) {
                    *dst = ((s.clamp(-1.0, 1.0) * 0.5 + 0.5) * u16::MAX as f32) as u16;
                }
            },
            err_fn,
            None,
        ),
        _ => return Err("Неподдерживаемый формат семплов аудиоустройства".to_string()),
    }
    .map_err(|e| format!("Не удалось открыть аудиопоток: {e}"))?;

    stream
        .play()
        .map_err(|e| format!("Не удалось запустить аудиопоток: {e}"))?;

    Ok((stream, sample_rate, channels))
}

fn fill_f32(ring: &Arc<Mutex<RingState>>, data: &mut [f32], channels: usize) {
    let Ok(mut state) = ring.lock() else {
        data.fill(0.0);
        return;
    };
    if state.paused {
        data.fill(0.0);
        return;
    }
    let gain = state.volume * state.volume;
    let mut consumed_frames = 0_u64;

    for frame in data.chunks_mut(channels.max(1)) {
        if let (Some(l), Some(r)) = (state.samples.pop_front(), state.samples.pop_front()) {
            consumed_frames += 1;
            if frame.len() == 1 {
                frame[0] = (l + r) * 0.5 * gain;
            } else {
                frame[0] = l * gain;
                frame[1] = r * gain;
                for ch in frame.iter_mut().skip(2) {
                    *ch = 0.0;
                }
            }
        } else {
            frame.fill(0.0);
        }
    }

    if consumed_frames > 0 {
        state.played_frames += consumed_frames;
    }
}

struct ActiveTrack {
    format: Box<dyn symphonia::core::formats::FormatReader>,
    decoder: Box<dyn symphonia::core::codecs::Decoder>,
    track_id: u32,
    app_track_id: String,
    duration_ms: u64,
    time_base: Option<TimeBase>,
    base_position_ms: u64,
    decoder_eof: bool,
    norm_gain: f32,
}

fn audio_thread_main(app: AppHandle, rx: mpsc::Receiver<AudioCommand>) {
    let ring = Arc::new(Mutex::new(RingState::new()));
    let mut output_stream: Option<Stream> = None;
    let mut device_rate: u32 = 48_000;
    let mut preferred_device: Option<String> = None;

    let mut eq_enabled = false;
    let mut eq_preamp_db = 0.0_f32;
    let mut eq_bands = [0.0_f32; 10];
    let mut eq = Equalizer::new(device_rate as f32);
    let mut normalize = false;

    let mut active: Option<ActiveTrack> = None;
    let mut last_emit = Instant::now();

    loop {
        // Drain pending commands, coalescing multiple Seeks into the latest one
        let mut pending_seek: Option<u64> = None;
        loop {
            match rx.try_recv() {
                Ok(cmd) => match cmd {
                    AudioCommand::PlayFile {
                        path,
                        codec_hint,
                        track_id,
                        duration_ms,
                    } => {
                        pending_seek = None;
                        if output_stream.is_none() {
                            match open_output_stream(preferred_device.as_deref(), ring.clone()) {
                                Ok((stream, sr, _)) => {
                                    device_rate = sr;
                                    eq.update(sr as f32, eq_enabled, eq_preamp_db, eq_bands);
                                    output_stream = Some(stream);
                                }
                                Err(err) => {
                                    let _ = app.emit("audio-error", err);
                                    continue;
                                }
                            }
                        }

                        if let Ok(mut s) = ring.lock() {
                            s.samples.clear();
                            s.paused = false;
                            s.played_frames = 0;
                            s.eof = false;
                        }
                        eq.reset_state();

                        match create_decoder(&path, codec_hint.as_deref(), track_id, duration_ms) {
                            Ok(track) => {
                                active = Some(track);
                                last_emit = Instant::now();
                            }
                            Err(err) => {
                                active = None;
                                let _ = app.emit("audio-error", err);
                            }
                        }
                    }
                    AudioCommand::Pause => {
                        if let Ok(mut s) = ring.lock() {
                            s.paused = true;
                        }
                        emit_progress(&app, &active, &ring, device_rate, false);
                    }
                    AudioCommand::Resume => {
                        if let Ok(mut s) = ring.lock() {
                            s.paused = false;
                        }
                        emit_progress(&app, &active, &ring, device_rate, true);
                    }
                    AudioCommand::Stop => {
                        pending_seek = None;
                        active = None;
                        if let Ok(mut s) = ring.lock() {
                            s.samples.clear();
                            s.paused = false;
                            s.played_frames = 0;
                            s.eof = false;
                        }
                    }
                    AudioCommand::Seek(ms) => {
                        pending_seek = Some(ms);
                    }
                    AudioCommand::SetVolume(vol) => {
                        if let Ok(mut s) = ring.lock() {
                            s.volume = vol.clamp(0.0, 1.0);
                        }
                    }
                    AudioCommand::SetEq {
                        enabled,
                        preamp_db,
                        bands,
                    } => {
                        eq_enabled = enabled;
                        eq_preamp_db = preamp_db;
                        eq_bands = bands;
                        eq.update(device_rate as f32, eq_enabled, eq_preamp_db, eq_bands);
                    }
                    AudioCommand::SetOutputDevice(dev) => {
                        if preferred_device != dev {
                            preferred_device = dev;
                            output_stream = None;
                            if active.is_some() {
                                if let Ok((stream, sr, _)) =
                                    open_output_stream(preferred_device.as_deref(), ring.clone())
                                {
                                    device_rate = sr;
                                    eq.update(sr as f32, eq_enabled, eq_preamp_db, eq_bands);
                                    output_stream = Some(stream);
                                }
                            }
                        }
                    }
                    AudioCommand::SetNormalize(val) => {
                        normalize = val;
                    }
                },
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => return,
            }
        }

        if let Some(ms) = pending_seek {
            let mut seek_done = false;
            if let Some(track) = active.as_mut() {
                let target_ms = if track.duration_ms > 0 {
                    ms.min(track.duration_ms)
                } else {
                    ms
                };
                let time = Time::from(target_ms as f64 / 1000.0);
                let res = track
                    .format
                    .seek(
                        SeekMode::Accurate,
                        SeekTo::Time {
                            time,
                            track_id: Some(track.track_id),
                        },
                    )
                    .or_else(|_| {
                        track.format.seek(
                            SeekMode::Coarse,
                            SeekTo::Time {
                                time,
                                track_id: Some(track.track_id),
                            },
                        )
                    });

                if let Ok(seeked) = res {
                    let actual_ms = if let Some(tb) = track.time_base {
                        let t = tb.calc_time(seeked.actual_ts);
                        t.seconds * 1000 + (t.frac * 1000.0).round() as u64
                    } else {
                        target_ms
                    };
                    track.base_position_ms = if track.duration_ms > 0 {
                        actual_ms.min(track.duration_ms)
                    } else {
                        actual_ms
                    };
                    track.decoder.reset();
                    track.decoder_eof = false;
                    eq.reset_state();
                    if let Ok(mut s) = ring.lock() {
                        s.samples.clear();
                        s.played_frames = 0;
                        s.eof = false;
                    }
                    seek_done = true;
                }
            }
            if seek_done {
                let paused = ring.lock().map(|s| s.paused).unwrap_or(false);
                emit_progress(&app, &active, &ring, device_rate, !paused);
                last_emit = Instant::now();
            }
        }

        let (buf_len, paused) = ring
            .lock()
            .map(|s| (s.samples.len(), s.paused))
            .unwrap_or((0, false));

        if let Some(track) = active.as_mut() {
            if !track.decoder_eof && buf_len < (device_rate as usize) {
                match track.format.next_packet() {
                    Ok(packet) => {
                        if packet.track_id() == track.track_id {
                            match track.decoder.decode(&packet) {
                                Ok(decoded) => {
                                    let spec = *decoded.spec();
                                    let channels = spec.channels.count().max(1);
                                    let src_rate = spec.rate.max(1);

                                    let mut sample_buf =
                                        SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
                                    sample_buf.copy_interleaved_ref(decoded);
                                    let interleaved = sample_buf.samples();
                                    let frame_count = interleaved.len() / channels;

                                    let mut out = Vec::with_capacity(frame_count * 2);
                                    if src_rate == device_rate {
                                        for i in 0..frame_count {
                                            let l = interleaved[i * channels];
                                            let r = if channels >= 2 {
                                                interleaved[i * channels + 1]
                                            } else {
                                                l
                                            };
                                            let (el, er) = eq.process_stereo(l, r);
                                            let (nl, nr) =
                                                apply_norm(el, er, normalize, &mut track.norm_gain);
                                            out.push(nl);
                                            out.push(nr);
                                        }
                                    } else {
                                        let ratio = src_rate as f64 / device_rate as f64;
                                        let out_frames =
                                            (frame_count as f64 / ratio).ceil() as usize;
                                        for i in 0..out_frames {
                                            let pos = i as f64 * ratio;
                                            let idx = pos as usize;
                                            let frac = (pos - idx as f64) as f32;
                                            let i0 = idx.min(frame_count.saturating_sub(1));
                                            let i1 = (idx + 1).min(frame_count.saturating_sub(1));
                                            let l0 = interleaved[i0 * channels];
                                            let l1 = interleaved[i1 * channels];
                                            let r0 = if channels >= 2 {
                                                interleaved[i0 * channels + 1]
                                            } else {
                                                l0
                                            };
                                            let r1 = if channels >= 2 {
                                                interleaved[i1 * channels + 1]
                                            } else {
                                                l1
                                            };
                                            let l = l0 + (l1 - l0) * frac;
                                            let r = r0 + (r1 - r0) * frac;
                                            let (el, er) = eq.process_stereo(l, r);
                                            let (nl, nr) =
                                                apply_norm(el, er, normalize, &mut track.norm_gain);
                                            out.push(nl);
                                            out.push(nr);
                                        }
                                    }

                                    if let Ok(mut s) = ring.lock() {
                                        s.samples.extend(out);
                                    }
                                }
                                Err(SymphoniaError::DecodeError(_)) => {}
                                Err(err) => {
                                    track.decoder_eof = true;
                                    let _ = app.emit("audio-error", err.to_string());
                                }
                            }
                        }
                    }
                    Err(SymphoniaError::IoError(ref e))
                        if e.kind() == std::io::ErrorKind::UnexpectedEof =>
                    {
                        track.decoder_eof = true;
                    }
                    Err(SymphoniaError::ResetRequired) => {
                        track.decoder.reset();
                    }
                    Err(_) => {
                        track.decoder_eof = true;
                    }
                }
            } else {
                thread::sleep(Duration::from_millis(5));
            }

            let is_eof = track.decoder_eof;
            let ended_id = track.app_track_id.clone();

            if last_emit.elapsed() >= Duration::from_millis(250) {
                emit_progress(&app, &active, &ring, device_rate, !paused);
                last_emit = Instant::now();
            }

            let empty = ring.lock().map(|s| s.samples.is_empty()).unwrap_or(true);
            if is_eof && empty {
                active = None;
                let _ = app.emit("audio-ended", ended_id);
            }
        } else {
            thread::sleep(Duration::from_millis(12));
        }
    }
}

#[inline]
fn apply_norm(l: f32, r: f32, enabled: bool, gain: &mut f32) -> (f32, f32) {
    if !enabled {
        return (l, r);
    }
    let peak = l.abs().max(r.abs());
    let target = 0.72_f32;
    let desired = if peak > 0.001 {
        (target / peak).clamp(0.4, 2.0)
    } else {
        *gain
    };
    *gain = *gain * 0.9995 + desired * 0.0005;
    ((l * *gain).clamp(-1.0, 1.0), (r * *gain).clamp(-1.0, 1.0))
}

fn emit_progress(
    app: &AppHandle,
    active: &Option<ActiveTrack>,
    ring: &Arc<Mutex<RingState>>,
    device_rate: u32,
    playing: bool,
) {
    let Some(track) = active.as_ref() else {
        return;
    };
    let played_frames = ring.lock().map(|s| s.played_frames).unwrap_or(0);
    let played_ms = (played_frames * 1000) / device_rate.max(1) as u64;
    let raw_pos = track.base_position_ms.saturating_add(played_ms);
    let position_ms = if track.duration_ms > 0 {
        raw_pos.min(track.duration_ms)
    } else {
        raw_pos
    };
    let _ = app.emit(
        "audio-progress",
        AudioProgressEvent {
            track_id: track.app_track_id.clone(),
            position_ms,
            duration_ms: track.duration_ms,
            playing,
        },
    );
}

fn create_decoder(
    path: &PathBuf,
    codec_hint: Option<&str>,
    app_track_id: String,
    duration_ms: u64,
) -> Result<ActiveTrack, String> {
    let file = File::open(path).map_err(|e| format!("Не удалось открыть аудиофайл: {e}"))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());

    let mut hint = Hint::new();
    if let Some(ext) = codec_hint {
        let lower = ext.to_lowercase();
        if lower.contains("flac") {
            hint.with_extension("flac");
        } else if lower.contains("aac") || lower.contains("mp4") {
            hint.with_extension("m4a");
        } else if lower.contains("ogg") {
            hint.with_extension("ogg");
        } else {
            hint.with_extension("mp3");
        }
    }

    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| format!("Не удалось распознать аудиоформат: {e}"))?;

    let format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| "В файле не найдена аудиодорожка".to_string())?;

    let track_id = track.id;
    let time_base = track.codec_params.time_base;
    let resolved_duration_ms = if duration_ms > 0 {
        duration_ms
    } else if let (Some(n_frames), Some(sr)) =
        (track.codec_params.n_frames, track.codec_params.sample_rate)
    {
        (n_frames * 1000) / sr.max(1) as u64
    } else {
        0
    };

    let decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("Не удалось создать декодер: {e}"))?;

    Ok(ActiveTrack {
        format,
        decoder,
        track_id,
        app_track_id,
        duration_ms: resolved_duration_ms,
        time_base,
        base_position_ms: 0,
        decoder_eof: false,
        norm_gain: 1.0,
    })
}
