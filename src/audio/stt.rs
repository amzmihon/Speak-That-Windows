use ort::session::Session;
use ort::value::{Tensor, TensorElementType, ValueType};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::watch;
use tracing::{info, warn};

use crate::audio::{ensure_ort_initialized, TtsEngine};
use crate::downloader::ModelDownloader;

const IDLE_UNLOAD_TIMEOUT: Duration = Duration::from_secs(300); // 5 minutes
const IDLE_CHECK_INTERVAL: Duration = Duration::from_secs(30);
const MAX_TOKENS_PER_STEP: usize = 10;

#[derive(Debug, Clone, PartialEq)]
pub enum SttStatus {
    Disabled,
    NotDownloaded,
    Downloading(f32),
    Ready,
    Transcribing,
    Error(String),
}

struct LoadedSttBundle {
    nemo: Session,
    encoder: Session,
    decoder_joint: Session,
    vocab: Vec<String>,
    blank_idx: usize,
    state1_dims: [usize; 3],
    state2_dims: [usize; 3],
    targets_i64: bool,
    target_len_i64: bool,
    last_used: Instant,
}

pub struct SttEngine {
    model_dir: PathBuf,
    status_tx: watch::Sender<SttStatus>,
    bundle: Arc<Mutex<Option<LoadedSttBundle>>>,
}

impl SttEngine {
    pub fn new(model_dir: PathBuf) -> (Self, watch::Receiver<SttStatus>) {
        let initial_status = if ModelDownloader::is_model_installed_in(&model_dir) {
            SttStatus::Ready
        } else {
            SttStatus::NotDownloaded
        };

        let (status_tx, status_rx) = watch::channel(initial_status);
        let bundle: Arc<Mutex<Option<LoadedSttBundle>>> = Arc::new(Mutex::new(None));

        // Reclaim ~670 MB ONNX sessions after 5 minutes of inactivity without blocking active inference
        let unload_ref = Arc::clone(&bundle);
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(IDLE_CHECK_INTERVAL);
            loop {
                ticker.tick().await;
                if let Ok(mut guard) = unload_ref.try_lock() {
                    if let Some(ref b) = *guard {
                        if b.last_used.elapsed() >= IDLE_UNLOAD_TIMEOUT {
                            *guard = None;
                            info!("Unloaded idle Parakeet-TDT ONNX sessions after 5 minutes to free memory.");
                        }
                    }
                }
            }
        });

        (
            Self {
                model_dir,
                status_tx,
                bundle,
            },
            status_rx,
        )
    }

    pub fn is_ready(&self) -> bool {
        ModelDownloader::is_model_installed_in(&self.model_dir)
    }

    pub fn set_status(&self, status: SttStatus) {
        let _ = self.status_tx.send(status);
    }

    /// Runs `nemo128` -> `encoder-model.int8` -> `decoder_joint-model.int8` TDT greedy decoding off the async worker.
    pub async fn transcribe(&self, audio_pcm_16k: &[f32]) -> Result<String, String> {
        if !self.is_ready() {
            return Err("STT Model is not downloaded yet. Please download it from Settings.".to_string());
        }
        if audio_pcm_16k.is_empty() {
            return Ok(String::new());
        }

        self.set_status(SttStatus::Transcribing);
        info!(
            "Transcribing {:.2}s audio ({} samples @ 16 kHz) with Parakeet-TDT 0.6B v3...",
            audio_pcm_16k.len() as f32 / 16_000.0,
            audio_pcm_16k.len()
        );

        let bundle_arc = Arc::clone(&self.bundle);
        let model_dir = self.model_dir.clone();
        let pcm = audio_pcm_16k.to_vec();

        let res = tokio::task::spawn_blocking(move || {
            let mut guard = bundle_arc
                .lock()
                .map_err(|_| "STT session lock poisoned".to_string())?;
            if guard.is_none() {
                *guard = Some(load_stt_bundle(&model_dir)?);
            }
            let stt = guard.as_mut().expect("loaded above");
            let text = run_parakeet_tdt_inference(stt, &pcm)?;
            stt.last_used = Instant::now();
            Ok::<String, String>(text)
        })
        .await
        .map_err(|e| format!("STT worker task panicked: {e}"))?;

        match &res {
            Ok(txt) => {
                info!("Parakeet-TDT transcribed {} chars: {:?}", txt.len(), txt);
                self.set_status(SttStatus::Ready);
            }
            Err(err) => {
                warn!("Parakeet-TDT transcription error: {err}");
                self.set_status(SttStatus::Error(err.clone()));
            }
        }

        res
    }
}

fn build_session(
    env: &ort::environment::Environment,
    path: &Path,
    threads: usize,
    label: &str,
) -> Result<Session, String> {
    let builder =
        Session::builder(env).map_err(|e| format!("Failed creating ORT builder for {label}: {e}"))?;
    let mut builder = builder
        .with_intra_threads(threads)
        .map_err(|e| format!("Failed setting intra threads for {label}: {e}"))?;
    builder
        .commit_from_file(path)
        .map_err(|e| format!("Failed loading {label}: {e}"))
}

fn load_stt_bundle(model_dir: &Path) -> Result<LoadedSttBundle, String> {
    let dll_path = TtsEngine::find_onnxruntime_dll();
    let env = ensure_ort_initialized(&dll_path)?;

    let nemo_path = model_dir.join("nemo128.onnx");
    let enc_path = model_dir.join("encoder-model.int8.onnx");
    let dec_path = model_dir.join("decoder_joint-model.int8.onnx");
    let vocab_path = model_dir.join("vocab.txt");

    info!("Loading Parakeet-TDT 0.6B v3 ONNX bundle from {:?}", model_dir);

    let vocab_raw = fs::read_to_string(&vocab_path)
        .map_err(|e| format!("Failed reading {:?}: {e}", vocab_path))?;
    let (vocab, blank_idx) = parse_vocab_lines(&vocab_raw)?;

    let nemo = build_session(&env, &nemo_path, 2, "nemo128.onnx")?;
    let encoder = build_session(&env, &enc_path, 4, "encoder-model.int8.onnx")?;
    let decoder_joint = build_session(&env, &dec_path, 2, "decoder_joint-model.int8.onnx")?;

    let state1_dims = extract_state_dims(&decoder_joint, "input_states_1").unwrap_or([2, 1, 640]);
    let state2_dims = extract_state_dims(&decoder_joint, "input_states_2").unwrap_or([2, 1, 640]);
    let targets_i64 = is_input_i64(&decoder_joint, "targets");
    let target_len_i64 = is_input_i64(&decoder_joint, "target_length");

    Ok(LoadedSttBundle {
        nemo,
        encoder,
        decoder_joint,
        vocab,
        blank_idx,
        state1_dims,
        state2_dims,
        targets_i64,
        target_len_i64,
        last_used: Instant::now(),
    })
}

fn extract_state_dims(session: &Session, input_name: &str) -> Option<[usize; 3]> {
    let inlet = session.inputs().iter().find(|i| i.name() == input_name)?;
    if let ValueType::Tensor { shape, .. } = inlet.dtype() {
        if shape.len() >= 3 {
            let d0 = usize::try_from(shape[0]).ok().filter(|&v| v > 0).unwrap_or(2);
            let d2 = usize::try_from(shape[2]).ok().filter(|&v| v > 0).unwrap_or(640);
            return Some([d0, 1, d2]);
        }
    }
    None
}

fn is_input_i64(session: &Session, input_name: &str) -> bool {
    session
        .inputs()
        .iter()
        .find(|i| i.name() == input_name)
        .map(|i| matches!(i.dtype(), ValueType::Tensor { ty: TensorElementType::Int64, .. }))
        .unwrap_or(false)
}

fn run_parakeet_tdt_inference(bundle: &mut LoadedSttBundle, pcm: &[f32]) -> Result<String, String> {
    // 1. Preprocessor: waveforms [1, N] f32, waveforms_lens [1] i64 -> features [1, 128, T], features_lens [1] i64
    let wav_tensor = Tensor::from_array(([1usize, pcm.len()], pcm.to_vec()))
        .map_err(|e| format!("waveforms tensor error: {e}"))?;
    let wav_len_tensor = Tensor::from_array(([1usize], vec![pcm.len() as i64]))
        .map_err(|e| format!("waveforms_lens tensor error: {e}"))?;

    let (feat_shape, feat_vec, feat_len_vec) = {
        let nemo_out = bundle
            .nemo
            .run(ort::inputs![
                "waveforms" => wav_tensor,
                "waveforms_lens" => wav_len_tensor
            ])
            .map_err(|e| format!("nemo128 run error: {e}"))?;

        let (f_shape, f_slice) = nemo_out[0]
            .try_extract_tensor::<f32>()
            .map_err(|e| format!("nemo features extract error: {e}"))?;
        let (_, l_slice) = nemo_out[1]
            .try_extract_tensor::<i64>()
            .map_err(|e| format!("nemo features_lens extract error: {e}"))?;
        let shape_usize: Vec<usize> = f_shape.iter().map(|&d| d.max(0) as usize).collect();
        (shape_usize, f_slice.to_vec(), l_slice.to_vec())
    };

    if feat_shape.len() != 3 || feat_len_vec.is_empty() {
        return Err(format!("Unexpected nemo128 output shape: {:?}", feat_shape));
    }

    // 2. Encoder: audio_signal [1, 128, T], length [1] i64 -> outputs [1, D, T_enc], encoded_lengths [1] i64
    let sig_tensor = Tensor::from_array((feat_shape, feat_vec))
        .map_err(|e| format!("audio_signal tensor error: {e}"))?;
    let sig_len_tensor = Tensor::from_array(([1usize], feat_len_vec))
        .map_err(|e| format!("encoder length tensor error: {e}"))?;

    let (d_dim, t_enc_max, enc_len, enc_data) = {
        let enc_out = bundle
            .encoder
            .run(ort::inputs![
                "audio_signal" => sig_tensor,
                "length" => sig_len_tensor
            ])
            .map_err(|e| format!("Parakeet encoder run error: {e}"))?;

        let (e_shape, e_slice) = enc_out[0]
            .try_extract_tensor::<f32>()
            .map_err(|e| format!("encoder outputs extract error: {e}"))?;
        let (_, el_slice) = enc_out[1]
            .try_extract_tensor::<i64>()
            .map_err(|e| format!("encoded_lengths extract error: {e}"))?;

        if e_shape.len() != 3 || el_slice.is_empty() {
            return Err(format!("Unexpected encoder output shape: {:?}", e_shape));
        }
        let d_dim = e_shape[1].max(0) as usize;
        let t_enc_max = e_shape[2].max(0) as usize;
        let enc_len = (el_slice[0].max(0) as usize).min(t_enc_max);
        (d_dim, t_enc_max, enc_len, e_slice.to_vec())
    };

    if enc_len == 0 || d_dim == 0 {
        return Ok(String::new());
    }

    // 3. TDT Greedy Decoder loop over encoder frames [0..enc_len)
    let vocab_size = bundle.vocab.len();
    let s1_len: usize = bundle.state1_dims.iter().product();
    let s2_len: usize = bundle.state2_dims.iter().product();
    let mut state1 = vec![0.0f32; s1_len];
    let mut state2 = vec![0.0f32; s2_len];
    let mut prev_token = bundle.blank_idx;
    let mut emitted: Vec<usize> = Vec::new();
    let mut t: usize = 0;
    let mut emitted_tokens_at_step: usize = 0;

    while t < enc_len {
        let mut frame = Vec::with_capacity(d_dim);
        for d in 0..d_dim {
            frame.push(enc_data[d * t_enc_max + t]);
        }

        let enc_frame_t = Tensor::from_array(([1usize, d_dim, 1usize], frame))
            .map_err(|e| format!("encoder_outputs frame tensor error: {e}"))?;
        let s1_t = Tensor::from_array((bundle.state1_dims, state1.clone()))
            .map_err(|e| format!("input_states_1 tensor error: {e}"))?;
        let s2_t = Tensor::from_array((bundle.state2_dims, state2.clone()))
            .map_err(|e| format!("input_states_2 tensor error: {e}"))?;

        let (logits_vec, next_s1, next_s2) = if bundle.targets_i64 && bundle.target_len_i64 {
            let tgt = Tensor::from_array(([1usize, 1usize], vec![prev_token as i64]))
                .map_err(|e| format!("targets tensor error: {e}"))?;
            let tlen = Tensor::from_array(([1usize], vec![1i64]))
                .map_err(|e| format!("target_length tensor error: {e}"))?;
            run_decoder_step(&mut bundle.decoder_joint, enc_frame_t, tgt.into(), tlen.into(), s1_t, s2_t)?
        } else if !bundle.targets_i64 && !bundle.target_len_i64 {
            let tgt = Tensor::from_array(([1usize, 1usize], vec![prev_token as i32]))
                .map_err(|e| format!("targets tensor error: {e}"))?;
            let tlen = Tensor::from_array(([1usize], vec![1i32]))
                .map_err(|e| format!("target_length tensor error: {e}"))?;
            run_decoder_step(&mut bundle.decoder_joint, enc_frame_t, tgt.into(), tlen.into(), s1_t, s2_t)?
        } else if bundle.targets_i64 {
            let tgt = Tensor::from_array(([1usize, 1usize], vec![prev_token as i64]))
                .map_err(|e| format!("targets tensor error: {e}"))?;
            let tlen = Tensor::from_array(([1usize], vec![1i32]))
                .map_err(|e| format!("target_length tensor error: {e}"))?;
            run_decoder_step(&mut bundle.decoder_joint, enc_frame_t, tgt.into(), tlen.into(), s1_t, s2_t)?
        } else {
            let tgt = Tensor::from_array(([1usize, 1usize], vec![prev_token as i32]))
                .map_err(|e| format!("targets tensor error: {e}"))?;
            let tlen = Tensor::from_array(([1usize], vec![1i64]))
                .map_err(|e| format!("target_length tensor error: {e}"))?;
            run_decoder_step(&mut bundle.decoder_joint, enc_frame_t, tgt.into(), tlen.into(), s1_t, s2_t)?
        };

        let (token, step) = tdt_step_argmax(&logits_vec, vocab_size)?;

        if token != bundle.blank_idx {
            state1 = next_s1;
            state2 = next_s2;
            prev_token = token;
            emitted.push(token);
            emitted_tokens_at_step += 1;
        }

        if step > 0 {
            t += step;
            emitted_tokens_at_step = 0;
        } else if token == bundle.blank_idx || emitted_tokens_at_step >= MAX_TOKENS_PER_STEP {
            t += 1;
            emitted_tokens_at_step = 0;
        }
    }

    Ok(decode_tokens(&emitted, &bundle.vocab, bundle.blank_idx))
}

fn run_decoder_step(
    session: &mut Session,
    enc_frame: Tensor<f32>,
    targets: ort::session::SessionInputValue<'_>,
    target_length: ort::session::SessionInputValue<'_>,
    s1: Tensor<f32>,
    s2: Tensor<f32>,
) -> Result<(Vec<f32>, Vec<f32>, Vec<f32>), String> {
    let out = session
        .run(ort::inputs![
            "encoder_outputs" => enc_frame,
            "targets" => targets,
            "target_length" => target_length,
            "input_states_1" => s1,
            "input_states_2" => s2
        ])
        .map_err(|e| format!("Parakeet decoder_joint run error: {e}"))?;

    let (_, logits) = out[0]
        .try_extract_tensor::<f32>()
        .map_err(|e| format!("decoder logits extract error: {e}"))?;
    let (_, next_s1) = out[1]
        .try_extract_tensor::<f32>()
        .map_err(|e| format!("output_states_1 extract error: {e}"))?;
    let (_, next_s2) = out[2]
        .try_extract_tensor::<f32>()
        .map_err(|e| format!("output_states_2 extract error: {e}"))?;

    Ok((logits.to_vec(), next_s1.to_vec(), next_s2.to_vec()))
}

pub fn parse_vocab_lines(raw: &str) -> Result<(Vec<String>, usize), String> {
    let mut max_id = 0usize;
    let mut entries = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim_end_matches(&['\r', '\n'][..]);
        if trimmed.is_empty() {
            continue;
        }
        if let Some((piece, id_str)) = trimmed.rsplit_once(' ') {
            if let Ok(id) = id_str.parse::<usize>() {
                max_id = max_id.max(id);
                entries.push((id, piece.to_string()));
            }
        }
    }
    if entries.is_empty() {
        return Err("vocab.txt is empty or invalid".to_string());
    }
    let mut vocab = vec![String::new(); max_id + 1];
    let mut blank_idx = max_id;
    for (id, piece) in entries {
        if piece == "<blk>" {
            blank_idx = id;
        }
        vocab[id] = piece;
    }
    Ok((vocab, blank_idx))
}

pub fn tdt_step_argmax(logits: &[f32], vocab_size: usize) -> Result<(usize, usize), String> {
    if logits.len() <= vocab_size {
        return Err(format!(
            "Decoder output length {} <= vocab size {} (expected duration logits tail)",
            logits.len(),
            vocab_size
        ));
    }
    let token = argmax(&logits[..vocab_size]);
    let step = argmax(&logits[vocab_size..]);
    Ok((token, step))
}

fn argmax(slice: &[f32]) -> usize {
    let mut best_idx = 0usize;
    let mut best_val = f32::NEG_INFINITY;
    for (idx, &val) in slice.iter().enumerate() {
        if val > best_val {
            best_val = val;
            best_idx = idx;
        }
    }
    best_idx
}

/// Decodes SentencePiece token IDs into trimmed UTF-8 text.
pub fn decode_tokens(tokens: &[usize], vocab: &[String], blank_idx: usize) -> String {
    let mut raw = String::new();
    for &id in tokens {
        if id == blank_idx {
            continue;
        }
        if let Some(piece) = vocab.get(id) {
            if (piece.starts_with("<|") && piece.ends_with("|>"))
                || piece == "<unk>"
                || piece == "<pad>"
                || piece == "<blk>"
            {
                continue;
            }
            raw.push_str(&piece.replace('\u{2581}', " "));
        }
    }
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_vocab_resolves_blank_and_decodes_sentencepiece() {
        let sample = "\u{2581}Hello 0\n, 1\n\u{2581}world 2\n! 3\n<blk> 4\n";
        let (vocab, blank) = parse_vocab_lines(sample).unwrap();
        assert_eq!(blank, 4);
        assert_eq!(
            decode_tokens(&[0, 1, 4, 2, 3], &vocab, blank),
            "Hello, world!"
        );
    }

    #[test]
    fn tdt_step_argmax_splits_token_and_duration_logits() {
        // vocab_size = 4, durations = 5 ([0,1,2,3,4])
        let logits = [0.1, 2.5, 0.2, -1.0, 0.0, 0.3, 4.1, 0.2, 0.1];
        let (tok, step) = tdt_step_argmax(&logits, 4).unwrap();
        assert_eq!(tok, 1);
        assert_eq!(step, 2);
        assert!(tdt_step_argmax(&logits[..4], 4).is_err());
    }
}
