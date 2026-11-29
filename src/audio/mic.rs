use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender, SyncSender};
use std::sync::{Arc, Mutex};
use tokio::sync::watch;
use tracing::{info, warn};

const TARGET_SAMPLE_RATE: u32 = 16_000;
const MIN_CLIP_SAMPLES_16K: usize = 2_400; // 150 ms at 16 kHz

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PushToTalkState {
    Idle,
    Listening,
    Processing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioDuckingState {
    Normal,
    Ducked, // -24 dB or paused when PTT is held
}

enum CaptureCmd {
    Start(SyncSender<Result<(), String>>),
    StopAndTake(SyncSender<Option<(Vec<f32>, u32)>>),
}

struct CaptureBuffer {
    samples: Vec<f32>,
    sample_rate: u32,
}

pub struct MicrophoneManager {
    ptt_state: watch::Sender<PushToTalkState>,
    ducking_state: watch::Sender<AudioDuckingState>,
    is_active: Arc<AtomicBool>,
    cmd_tx: Sender<CaptureCmd>,
}

impl MicrophoneManager {
    pub fn new() -> (
        Self,
        watch::Receiver<PushToTalkState>,
        watch::Receiver<AudioDuckingState>,
    ) {
        let (ptt_tx, ptt_rx) = watch::channel(PushToTalkState::Idle);
        let (duck_tx, duck_rx) = watch::channel(AudioDuckingState::Normal);
        let is_active = Arc::new(AtomicBool::new(false));
        let (cmd_tx, cmd_rx) = mpsc::channel::<CaptureCmd>();

        // Dedicated OS thread owns cpal::Stream (!Send + !Sync on Windows)
        std::thread::spawn(move || {
            let mut active_stream: Option<Stream> = None;
            let mut active_buf: Option<Arc<Mutex<CaptureBuffer>>> = None;

            while let Ok(cmd) = cmd_rx.recv() {
                match cmd {
                    CaptureCmd::Start(reply) => {
                        drop(active_stream.take());
                        active_buf = None;
                        match start_cpal_capture() {
                            Ok((stream, buf)) => {
                                active_stream = Some(stream);
                                active_buf = Some(buf);
                                let _ = reply.send(Ok(()));
                            }
                            Err(e) => {
                                let _ = reply.send(Err(e));
                            }
                        }
                    }
                    CaptureCmd::StopAndTake(reply) => {
                        // Drop stream first so callback stops writing immediately
                        drop(active_stream.take());
                        let out = active_buf.take().and_then(|b| {
                            b.lock()
                                .ok()
                                .map(|mut g| (std::mem::take(&mut g.samples), g.sample_rate))
                        });
                        let _ = reply.send(out);
                    }
                }
            }
        });

        (
            Self {
                ptt_state: ptt_tx,
                ducking_state: duck_tx,
                is_active,
                cmd_tx,
            },
            ptt_rx,
            duck_rx,
        )
    }

    pub fn is_listening(&self) -> bool {
        self.is_active.load(Ordering::SeqCst)
    }

    /// Starts real 16 kHz normalized cpal microphone capture; returns `Err` cleanly if unavailable.
    pub fn on_ptt_press(&self) -> Result<(), String> {
        if self.is_active.swap(true, Ordering::SeqCst) {
            return Ok(());
        }

        let (reply_tx, reply_rx) = mpsc::sync_channel(1);
        if self.cmd_tx.send(CaptureCmd::Start(reply_tx)).is_err() {
            self.is_active.store(false, Ordering::SeqCst);
            return Err("Microphone worker thread exited".to_string());
        }

        match reply_rx.recv() {
            Ok(Ok(())) => {
                info!("Push-to-Talk engaged: cpal mic capture active & TTS ducked");
                let _ = self.ducking_state.send(AudioDuckingState::Ducked);
                let _ = self.ptt_state.send(PushToTalkState::Listening);
                Ok(())
            }
            Ok(Err(e)) => {
                self.is_active.store(false, Ordering::SeqCst);
                warn!("Could not start cpal microphone capture: {e}");
                Err(e)
            }
            Err(_) => {
                self.is_active.store(false, Ordering::SeqCst);
                Err("Timed out starting microphone capture".to_string())
            }
        }
    }

    /// Stops cpal capture, restores ducking state, resamples to 16 kHz mono f32, and filters `< 150 ms` clips.
    pub fn stop_and_take_pcm(&self) -> Option<Vec<f32>> {
        if !self.is_active.swap(false, Ordering::SeqCst) {
            return None;
        }

        info!("Push-to-Talk released: stopping mic capture and restoring volume");
        let _ = self.ptt_state.send(PushToTalkState::Processing);
        let _ = self.ducking_state.send(AudioDuckingState::Normal);

        let (reply_tx, reply_rx) = mpsc::sync_channel(1);
        let captured = if self.cmd_tx.send(CaptureCmd::StopAndTake(reply_tx)).is_ok() {
            reply_rx.recv().ok().flatten()
        } else {
            None
        };

        let _ = self.ptt_state.send(PushToTalkState::Idle);

        let (raw_samples, src_rate) = captured?;
        let pcm_16k = resample_to_16khz(&raw_samples, src_rate);
        if pcm_16k.len() < MIN_CLIP_SAMPLES_16K {
            info!(
                "Captured audio too short ({} samples < {} min @ 16 kHz); ignoring",
                pcm_16k.len(),
                MIN_CLIP_SAMPLES_16K
            );
            return None;
        }
        info!(
            "Captured {} mono samples @ {} Hz -> {} samples @ 16 kHz",
            raw_samples.len(),
            src_rate,
            pcm_16k.len()
        );
        Some(pcm_16k)
    }

    /// Convenience wrapper matching legacy signature when caller discards PCM.
    #[allow(dead_code)]
    pub fn on_ptt_release(&self) {
        let _ = self.stop_and_take_pcm();
    }
}

fn start_cpal_capture() -> Result<(Stream, Arc<Mutex<CaptureBuffer>>), String> {
    let host = cpal::default_host();
    let device = host
        .default_input_device()
        .ok_or_else(|| "No default microphone input device found".to_string())?;
    let supported = device
        .default_input_config()
        .map_err(|e| format!("Failed reading default input config: {e}"))?;

    let sample_rate = supported.sample_rate().0;
    let channels = (supported.channels() as usize).max(1);
    let fmt = supported.sample_format();
    let config: cpal::StreamConfig = supported.into();

    let buf = Arc::new(Mutex::new(CaptureBuffer {
        samples: Vec::with_capacity(sample_rate as usize * 4),
        sample_rate,
    }));
    let buf_cb = Arc::clone(&buf);

    let err_fn = |err: cpal::StreamError| {
        warn!("cpal input stream error: {err}");
    };

    let stream = match fmt {
        SampleFormat::F32 => device.build_input_stream(
            &config,
            move |data: &[f32], _| push_mono(&buf_cb, channels, data, |&s| s),
            err_fn,
            None,
        ),
        SampleFormat::I16 => device.build_input_stream(
            &config,
            move |data: &[i16], _| {
                push_mono(&buf_cb, channels, data, |&s| s as f32 / i16::MAX as f32)
            },
            err_fn,
            None,
        ),
        SampleFormat::U16 => device.build_input_stream(
            &config,
            move |data: &[u16], _| {
                push_mono(&buf_cb, channels, data, |&s| {
                    (s as f32 - 32768.0) / 32768.0
                })
            },
            err_fn,
            None,
        ),
        SampleFormat::I32 => device.build_input_stream(
            &config,
            move |data: &[i32], _| {
                push_mono(&buf_cb, channels, data, |&s| s as f32 / i32::MAX as f32)
            },
            err_fn,
            None,
        ),
        SampleFormat::F64 => device.build_input_stream(
            &config,
            move |data: &[f64], _| push_mono(&buf_cb, channels, data, |&s| s as f32),
            err_fn,
            None,
        ),
        other => {
            return Err(format!("Unsupported microphone sample format: {:?}", other));
        }
    }
    .map_err(|e| format!("Failed building input audio stream: {e}"))?;

    stream
        .play()
        .map_err(|e| format!("Failed starting microphone audio stream: {e}"))?;
    Ok((stream, buf))
}

fn push_mono<T>(
    buf: &Arc<Mutex<CaptureBuffer>>,
    channels: usize,
    data: &[T],
    to_f32: impl Fn(&T) -> f32,
) {
    if let Ok(mut guard) = buf.lock() {
        for frame in data.chunks(channels) {
            let sum: f32 = frame.iter().map(&to_f32).sum();
            guard.samples.push((sum / frame.len() as f32).clamp(-1.0, 1.0));
        }
    }
}

/// Resamples mono audio from `src_rate` to `16_000 Hz` via linear interpolation.
pub fn resample_to_16khz(samples: &[f32], src_rate: u32) -> Vec<f32> {
    if samples.is_empty() || src_rate == 0 {
        return Vec::new();
    }
    if src_rate == TARGET_SAMPLE_RATE {
        return samples.to_vec();
    }
    let ratio = src_rate as f64 / TARGET_SAMPLE_RATE as f64;
    let out_len = ((samples.len() as f64) / ratio).round() as usize;
    if out_len == 0 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let pos = i as f64 * ratio;
        let idx = pos.floor() as usize;
        let frac = (pos - idx as f64) as f32;
        let s0 = samples[idx.min(samples.len() - 1)];
        let s1 = samples[(idx + 1).min(samples.len() - 1)];
        out.push(s0 + (s1 - s0) * frac);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resamples_48khz_to_16khz_preserving_duration_and_tone() {
        // 1 second of 440 Hz sine at 48 kHz -> should become 16,000 samples at 16 kHz
        let src: Vec<f32> = (0..48_000)
            .map(|i| (2.0 * std::f32::consts::PI * 440.0 * i as f32 / 48_000.0).sin())
            .collect();
        let out = resample_to_16khz(&src, 48_000);
        assert_eq!(out.len(), 16_000);
        let peak = out.iter().map(|v| v.abs()).fold(0.0f32, f32::max);
        assert!(peak > 0.95 && peak <= 1.0);
    }

    #[test]
    fn min_clip_guard_threshold_matches_150ms() {
        assert_eq!(MIN_CLIP_SAMPLES_16K, 2_400);
    }
}
