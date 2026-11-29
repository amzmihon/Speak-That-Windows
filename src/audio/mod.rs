pub mod g2p;
pub mod mic;
pub mod stt;
pub mod tts;

pub use mic::{AudioDuckingState, MicrophoneManager, PushToTalkState};
pub use stt::{SttEngine, SttStatus};
pub use tts::{PlaybackState, TtsEngine};

use ort::environment::Environment;
use std::path::Path;
use std::sync::OnceLock;

static ORT_ENV: OnceLock<Result<Environment, String>> = OnceLock::new();

/// Initializes ONNX Runtime cleanly at most once per process and returns the shared Environment handle.
pub fn ensure_ort_initialized(dll_path: &Path) -> Result<Environment, String> {
    ORT_ENV
        .get_or_init(|| {
            let builder = ort::init_from(dll_path).map_err(|e| {
                format!("Failed to dynamically load onnxruntime.dll ({dll_path:?}): {e}")
            })?;
            builder
                .with_name("SpeakThat")
                .build()
                .map_err(|e| format!("Failed to build ONNX Runtime environment: {e}"))
        })
        .clone()
}
