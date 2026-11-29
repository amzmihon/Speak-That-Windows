use futures_util::StreamExt;
use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::watch;

#[derive(Debug, Clone, Copy)]
pub struct ModelAssetSpec {
    pub file_name: &'static str,
    pub url: &'static str,
    pub expected_bytes: u64,
    pub expected_sha256: &'static str,
}

pub const PARAKEET_BUNDLE_SPECS: [ModelAssetSpec; 4] = [
    ModelAssetSpec {
        file_name: "nemo128.onnx",
        url: "https://huggingface.co/istupakov/parakeet-tdt-0.6b-v3-onnx/resolve/main/nemo128.onnx",
        expected_bytes: 139_764,
        expected_sha256: "a9fde1486ebfcc08f328d75ad4610c67835fea58c73ba57e3209a6f6cf019e9f",
    },
    ModelAssetSpec {
        file_name: "encoder-model.int8.onnx",
        url: "https://huggingface.co/istupakov/parakeet-tdt-0.6b-v3-onnx/resolve/main/encoder-model.int8.onnx",
        expected_bytes: 652_183_999,
        expected_sha256: "6139d2fa7e1b086097b277c7149725edbab89cc7c7ae64b23c741be4055aff09",
    },
    ModelAssetSpec {
        file_name: "decoder_joint-model.int8.onnx",
        url: "https://huggingface.co/istupakov/parakeet-tdt-0.6b-v3-onnx/resolve/main/decoder_joint-model.int8.onnx",
        expected_bytes: 18_202_004,
        expected_sha256: "eea7483ee3d1a30375daedc8ed83e3960c91b098812127a0d99d1c8977667a70",
    },
    ModelAssetSpec {
        file_name: "vocab.txt",
        url: "https://huggingface.co/istupakov/parakeet-tdt-0.6b-v3-onnx/resolve/main/vocab.txt",
        expected_bytes: 93_939,
        expected_sha256: "d58544679ea4bc6ac563d1f545eb7d474bd6cfa467f0a6e2c1dc1c7d37e3c35d",
    },
];

pub const PARAKEET_TOTAL_BYTES: u64 = 139_764 + 652_183_999 + 18_202_004 + 93_939;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum DownloadState {
    NotInstalled,
    Downloading {
        progress: f32, // 0.0 to 1.0
        bytes_downloaded: u64,
        total_bytes: u64,
        speed_bps: u64,
        current_file: String,
        file_index: usize,
        total_files: usize,
    },
    Paused {
        bytes_downloaded: u64,
        total_bytes: u64,
    },
    VerifyingHash,
    Installed,
    Error(String),
}

pub struct ModelDownloader {
    client: Client,
    state_tx: watch::Sender<DownloadState>,
}

impl ModelDownloader {
    pub fn new() -> (Self, watch::Receiver<DownloadState>) {
        let (state_tx, state_rx) = watch::channel(DownloadState::NotInstalled);
        (
            Self {
                client: Client::builder()
                    .user_agent("SpeakThat-Desktop/0.3.0")
                    .build()
                    .unwrap_or_default(),
                state_tx,
            },
            state_rx,
        )
    }

    pub fn model_dir() -> PathBuf {
        let base = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("."));
        base.join("SpeakThat")
            .join("models")
            .join("parakeet-tdt-0.6b-v3")
    }

    pub fn is_model_installed_in(dir: &Path) -> bool {
        PARAKEET_BUNDLE_SPECS.iter().all(|spec| {
            let path = dir.join(spec.file_name);
            fs::metadata(path)
                .map(|m| m.is_file() && m.len() == spec.expected_bytes)
                .unwrap_or(false)
        })
    }

    pub fn is_model_installed() -> bool {
        Self::is_model_installed_in(&Self::model_dir())
    }

    /// Streams `path` in 64 KB chunks through SHA-256 (< 1 MB RAM) and verifies against `expected_hex`.
    pub fn verify_file_sha256_streaming(path: &Path, expected_hex: &str) -> Result<(), String> {
        let mut file = File::open(path)
            .map_err(|e| format!("Failed to open {:?} for checksum verification: {e}", path))?;
        let mut hasher = Sha256::new();
        let mut buf = vec![0u8; 65_536];
        loop {
            let n = file
                .read(&mut buf)
                .map_err(|e| format!("Failed reading {:?} during verification: {e}", path))?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        let calculated = format!("{:x}", hasher.finalize());
        if calculated != expected_hex {
            return Err(format!(
                "Checksum mismatch for {:?}: got {}, expected {}",
                path.file_name().unwrap_or_default(),
                calculated,
                expected_hex
            ));
        }
        Ok(())
    }

    pub async fn start_download(self: Arc<Self>) -> Result<(), String> {
        if let Err(err) = self.download_bundle().await {
            let _ = self.state_tx.send(DownloadState::Error(err.clone()));
            return Err(err);
        }
        Ok(())
    }

    async fn download_bundle(&self) -> Result<(), String> {
        let dir = Self::model_dir();
        tokio::fs::create_dir_all(&dir)
            .await
            .map_err(|e| format!("Failed to create models directory: {e}"))?;

        let total_files = PARAKEET_BUNDLE_SPECS.len();
        let mut completed_prefix_bytes: u64 = 0;

        for (idx, spec) in PARAKEET_BUNDLE_SPECS.iter().enumerate() {
            let file_index = idx + 1;
            let final_path = dir.join(spec.file_name);
            let part_path = dir.join(format!("{}.part", spec.file_name));

            // Skip already-verified files cleanly on retry
            if let Ok(meta) = tokio::fs::metadata(&final_path).await {
                if meta.len() == spec.expected_bytes
                    && Self::verify_file_sha256_streaming(&final_path, spec.expected_sha256).is_ok()
                {
                    completed_prefix_bytes += spec.expected_bytes;
                    let _ = self.state_tx.send(DownloadState::Downloading {
                        progress: (completed_prefix_bytes as f32 / PARAKEET_TOTAL_BYTES as f32)
                            .min(1.0),
                        bytes_downloaded: completed_prefix_bytes,
                        total_bytes: PARAKEET_TOTAL_BYTES,
                        speed_bps: 0,
                        current_file: spec.file_name.to_string(),
                        file_index,
                        total_files,
                    });
                    continue;
                } else {
                    let _ = tokio::fs::remove_file(&final_path).await;
                }
            }

            self.download_single_asset(
                spec,
                &final_path,
                &part_path,
                completed_prefix_bytes,
                file_index,
                total_files,
            )
            .await?;

            completed_prefix_bytes += spec.expected_bytes;
        }

        let _ = self.state_tx.send(DownloadState::Installed);
        Ok(())
    }

    async fn download_single_asset(
        &self,
        spec: &ModelAssetSpec,
        final_path: &Path,
        part_path: &Path,
        completed_prefix_bytes: u64,
        file_index: usize,
        total_files: usize,
    ) -> Result<(), String> {
        let mut existing_bytes = match tokio::fs::metadata(part_path).await {
            Ok(m) if m.len() <= spec.expected_bytes => m.len(),
            Ok(_) => {
                let _ = tokio::fs::remove_file(part_path).await;
                0
            }
            Err(_) => 0,
        };

        let mut verified_in_flight = false;
        let mut in_flight_hasher = Sha256::new();

        if existing_bytes < spec.expected_bytes {
            let mut req = self.client.get(spec.url);
            if existing_bytes > 0 {
                req = req.header("Range", format!("bytes={}-", existing_bytes));
            }

            let res = req
                .send()
                .await
                .map_err(|e| format!("Network error downloading {}: {e}", spec.file_name))?;
            let status = res.status();

            let mut file = if status == StatusCode::PARTIAL_CONTENT {
                OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(part_path)
                    .map_err(|e| format!("Failed opening {:?} for append: {e}", part_path))?
            } else if status == StatusCode::OK {
                existing_bytes = 0;
                verified_in_flight = true;
                OpenOptions::new()
                    .create(true)
                    .write(true)
                    .truncate(true)
                    .open(part_path)
                    .map_err(|e| format!("Failed opening {:?} for write: {e}", part_path))?
            } else if status == StatusCode::RANGE_NOT_SATISFIABLE {
                let _ = tokio::fs::remove_file(part_path).await;
                return Err(format!(
                    "Resume offset rejected (HTTP 416) for {}; please retry.",
                    spec.file_name
                ));
            } else {
                return Err(format!(
                    "HTTP {} while downloading {}",
                    status, spec.file_name
                ));
            };

            let mut file_downloaded = existing_bytes;
            let mut last_instant = Instant::now();
            let mut last_agg_downloaded = completed_prefix_bytes + file_downloaded;
            let mut stream = res.bytes_stream();

            while let Some(chunk) = stream.next().await {
                let chunk = chunk
                    .map_err(|e| format!("Download interrupted on {}: {e}", spec.file_name))?;
                file.write_all(&chunk)
                    .map_err(|e| format!("Disk write error on {}: {e}", spec.file_name))?;
                if verified_in_flight {
                    in_flight_hasher.update(&chunk);
                }
                file_downloaded += chunk.len() as u64;

                let elapsed = last_instant.elapsed();
                if elapsed.as_millis() >= 250 {
                    let agg_downloaded = completed_prefix_bytes + file_downloaded;
                    let speed_bps = if elapsed.as_secs_f32() > 0.0 {
                        (agg_downloaded.saturating_sub(last_agg_downloaded) as f32
                            / elapsed.as_secs_f32()) as u64
                    } else {
                        0
                    };
                    last_instant = Instant::now();
                    last_agg_downloaded = agg_downloaded;
                    let progress = (agg_downloaded as f32 / PARAKEET_TOTAL_BYTES as f32).min(1.0);

                    let _ = self.state_tx.send(DownloadState::Downloading {
                        progress,
                        bytes_downloaded: agg_downloaded,
                        total_bytes: PARAKEET_TOTAL_BYTES,
                        speed_bps,
                        current_file: spec.file_name.to_string(),
                        file_index,
                        total_files,
                    });
                }
            }
            file.flush()
                .map_err(|e| format!("Disk flush failed on {}: {e}", spec.file_name))?;
        }

        let _ = self.state_tx.send(DownloadState::VerifyingHash);

        let verify_res = if verified_in_flight {
            let calculated = format!("{:x}", in_flight_hasher.finalize());
            let actual_len = tokio::fs::metadata(part_path)
                .await
                .map(|m| m.len())
                .unwrap_or(0);
            if actual_len != spec.expected_bytes {
                Err(format!(
                    "Incomplete download for {}: {} of {} bytes",
                    spec.file_name, actual_len, spec.expected_bytes
                ))
            } else if calculated != spec.expected_sha256 {
                Err(format!(
                    "Checksum mismatch for {}: got {}, expected {}",
                    spec.file_name, calculated, spec.expected_sha256
                ))
            } else {
                Ok(())
            }
        } else {
            Self::verify_file_sha256_streaming(part_path, spec.expected_sha256)
        };

        if let Err(err) = verify_res {
            let _ = tokio::fs::remove_file(part_path).await;
            let _ = tokio::fs::remove_file(final_path).await;
            return Err(err);
        }

        if final_path.exists() {
            let _ = tokio::fs::remove_file(final_path).await;
        }
        tokio::fs::rename(part_path, final_path)
            .await
            .map_err(|e| format!("Failed finalizing {}: {e}", spec.file_name))?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_test_dir(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "speakthat_dl_test_{}_{}",
            tag,
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn bundle_validation_requires_all_four_exact_files() {
        let dir = temp_test_dir("bundle");
        assert!(!ModelDownloader::is_model_installed_in(&dir));

        for spec in PARAKEET_BUNDLE_SPECS {
            let fp = dir.join(spec.file_name);
            let f = File::create(&fp).unwrap();
            f.set_len(spec.expected_bytes).unwrap();
        }
        assert!(ModelDownloader::is_model_installed_in(&dir));

        // Corrupt size by 1 byte -> must report false
        let corrupt = File::create(dir.join("vocab.txt")).unwrap();
        corrupt.set_len(100).unwrap();
        assert!(!ModelDownloader::is_model_installed_in(&dir));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn streaming_sha256_verifies_multi_chunk_files_and_rejects_mismatch() {
        let dir = temp_test_dir("sha");
        let path = dir.join("chunked.bin");
        // 150 KB (> 64 KB buffer)
        let payload = vec![0x5Au8; 150_000];
        fs::write(&path, &payload).unwrap();

        let mut h = Sha256::new();
        h.update(&payload);
        let expected = format!("{:x}", h.finalize());

        assert!(ModelDownloader::verify_file_sha256_streaming(&path, &expected).is_ok());
        assert!(ModelDownloader::verify_file_sha256_streaming(
            &path,
            "0000000000000000000000000000000000000000000000000000000000000000"
        )
        .is_err());

        let _ = fs::remove_dir_all(&dir);
    }
}
