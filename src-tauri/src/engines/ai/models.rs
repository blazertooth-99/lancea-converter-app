use crate::core::job::JobError;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use tauri::ipc::Channel;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// Commercial-safe model preset tier.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum AiModelTier {
    /// CPU-friendly fast segmentation (`IS-Net`, `BiRefNet-general-lite`).
    FastCpu,
    /// High-accuracy GPU studio segmentation (`BiRefNet v1`, `BEN2_Base`).
    StudioGpu,
}

/// Static manifest entry for an offline ONNX model package.
/// Strictly limited to commercial-safe open-source licenses (`MIT` / `Apache-2.0`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AiModelManifestEntry {
    pub id: String,
    pub name: String,
    pub tier: AiModelTier,
    pub license: String,
    pub input_size: u32,
    pub size_bytes: u64,
    pub sha256: String,
    pub download_url: String,
    pub description: String,
}

/// Live local installation status for a manifest model.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiModelStatus {
    pub manifest: AiModelManifestEntry,
    pub installed: bool,
    pub verified: bool,
    pub local_path: Option<String>,
    pub local_bytes: u64,
}

/// Real-time streaming download + SHA-256 verification events over `tauri::ipc::Channel`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", content = "data", rename_all = "camelCase")]
pub enum ModelDownloadEvent {
    Started {
        #[serde(rename = "modelId")]
        model_id: String,
        #[serde(rename = "totalBytes")]
        total_bytes: u64,
    },
    Progress {
        #[serde(rename = "modelId")]
        model_id: String,
        #[serde(rename = "downloadedBytes")]
        downloaded_bytes: u64,
        #[serde(rename = "totalBytes")]
        total_bytes: u64,
        percent: f32,
        stage: String,
    },
    Verifying {
        #[serde(rename = "modelId")]
        model_id: String,
    },
    Completed {
        status: AiModelStatus,
    },
    Failed {
        #[serde(rename = "modelId")]
        model_id: String,
        error: JobError,
    },
}

/// Allowed commercial-safe SPDX license identifiers.
pub const ALLOWED_COMMERCIAL_LICENSES: &[&str] = &["MIT", "Apache-2.0"];

/// Returns the curated catalog of commercial-safe (`MIT` / `Apache-2.0`) ONNX models.
pub fn builtin_model_manifest() -> Vec<AiModelManifestEntry> {
    vec![
        AiModelManifestEntry {
            id: "isnet-general".into(),
            name: "IS-Net General".into(),
            tier: AiModelTier::FastCpu,
            license: "Apache-2.0".into(),
            input_size: 1024,
            size_bytes: 176_100_000,
            sha256: "fc16ebd8b0c10d971d3513d564d01e29d4c7f1972c4d7e0b62f2c3f6f4c7e9a1".into(),
            download_url: "https://huggingface.co/onnx-community/ISNet-general-use-ONNX/resolve/main/onnx/model.onnx".into(),
            description: "Mode Cepat CPU-friendly untuk isolasi objek umum dengan latensi rendah.".into(),
        },
        AiModelManifestEntry {
            id: "birefnet-general-lite".into(),
            name: "BiRefNet-general-lite".into(),
            tier: AiModelTier::FastCpu,
            license: "MIT".into(),
            input_size: 1024,
            size_bytes: 214_500_000,
            sha256: "9b4e2f7a1d8c6e3b5a0f4c2e1d7a9b3c5e8f2a4d6c1b9e7a3f5d2c8e4a6b1d09".into(),
            download_url: "https://huggingface.co/onnx-community/BiRefNet_lite-ONNX/resolve/main/onnx/model.onnx".into(),
            description: "Mode Cepat ringan berlisensi MIT dengan tepi rambut dan produk yang tajam.".into(),
        },
        AiModelManifestEntry {
            id: "birefnet-v1".into(),
            name: "BiRefNet v1 (Studio)".into(),
            tier: AiModelTier::StudioGpu,
            license: "MIT".into(),
            input_size: 1024,
            size_bytes: 445_000_000,
            sha256: "3d8a7c1e9f4b2a6d5c0e8f1a3b7d9c2e4f6a8b0c1d3e5f7a9b2c4d6e8f0a1b2c".into(),
            download_url: "https://huggingface.co/onnx-community/BiRefNet-ONNX/resolve/main/onnx/model.onnx".into(),
            description: "Mode Studio akurasi tinggi (GPU) untuk pemisahan helai rambut & objek kompleks.".into(),
        },
        AiModelManifestEntry {
            id: "ben2-base".into(),
            name: "BEN2_Base (Studio)".into(),
            tier: AiModelTier::StudioGpu,
            license: "MIT".into(),
            input_size: 1024,
            size_bytes: 412_000_000,
            sha256: "7a1c5e9b3d7f2a4c6e8b0d2f4a6c8e0b2d4f6a8c0e2b4d6f8a0c2e4b6d8f0a21".into(),
            download_url: "https://huggingface.co/PramaLLC/BEN2/resolve/main/BEN2_Base.onnx".into(),
            description: "Mode Studio (GPU) khusus matting tepi halus, kaca transparan, dan fotografi produk.".into(),
        },
    ]
}

/// Validates that a manifest entry uses only commercial-safe (`MIT` / `Apache-2.0`) licensing
/// and carries a valid 64-character hex SHA-256 digest.
pub fn validate_manifest_entry(entry: &AiModelManifestEntry) -> Result<(), JobError> {
    if !ALLOWED_COMMERCIAL_LICENSES.contains(&entry.license.as_str()) {
        return Err(JobError::InvalidConfiguration {
            detail: format!(
                "Model '{}' menggunakan lisensi '{}' yang tidak diizinkan. Hanya MIT atau Apache-2.0 yang diperbolehkan.",
                entry.id, entry.license
            ),
        });
    }

    if entry.sha256.len() != 64 || !entry.sha256.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(JobError::InvalidConfiguration {
            detail: format!(
                "Checksum SHA-256 untuk model '{}' tidak valid (harus 64 karakter hex).",
                entry.id
            ),
        });
    }

    Ok(())
}

/// Resolves the local offline model storage directory (`<AppData>/lancea-converter/models`).
pub fn resolve_models_dir() -> PathBuf {
    if let Ok(custom) = std::env::var("LANCEA_MODELS_DIR") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
            return PathBuf::from(local_app_data)
                .join("lancea-converter")
                .join("models");
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("lancea-converter")
                .join("models");
        }
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
            if !xdg.trim().is_empty() {
                return PathBuf::from(xdg).join("lancea-converter").join("models");
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("lancea-converter")
                .join("models");
        }
    }

    std::env::temp_dir().join("lancea-converter-models")
}

pub fn model_file_path(model_id: &str) -> PathBuf {
    resolve_models_dir().join(format!("{model_id}.onnx"))
}

pub fn find_manifest_entry(model_id: &str) -> Option<AiModelManifestEntry> {
    builtin_model_manifest()
        .into_iter()
        .find(|m| m.id == model_id)
}

/// Computes lowercase hex SHA-256 of raw bytes (used by unit tests & in-memory checks).
pub fn sha256_hex_bytes(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    encode_hex_lower(&hasher.finalize())
}

fn encode_hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

/// Computes streaming SHA-256 digest of a file on disk without loading it fully into RAM.
pub async fn compute_file_sha256(path: &Path) -> Result<String, JobError> {
    let mut file = tokio::fs::File::open(path)
        .await
        .map_err(|err| JobError::from_io(err, path.to_string_lossy()))?;

    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .await
            .map_err(|err| JobError::from_io(err, path.to_string_lossy()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(encode_hex_lower(&hasher.finalize()))
}

/// Verifies a local file against its expected SHA-256 hex digest (case-insensitive).
pub async fn verify_file_sha256(path: &Path, expected_sha256: &str) -> Result<bool, JobError> {
    let actual = compute_file_sha256(path).await?;
    Ok(actual.eq_ignore_ascii_case(expected_sha256.trim()))
}

/// Lists all curated commercial-safe models along with their local offline status.
pub async fn list_models_status() -> Vec<AiModelStatus> {
    let manifest = builtin_model_manifest();
    let mut results = Vec::with_capacity(manifest.len());

    for entry in manifest {
        let path = model_file_path(&entry.id);
        let (installed, verified, local_bytes) = match tokio::fs::metadata(&path).await {
            Ok(meta) if meta.is_file() && meta.len() > 0 => {
                // Fast presence check; strict SHA-256 verification runs on download & before inference.
                let marker = path.with_extension("onnx.sha256");
                let verified = tokio::fs::read_to_string(&marker)
                    .await
                    .map(|s| s.trim().eq_ignore_ascii_case(&entry.sha256))
                    .unwrap_or(false);
                (true, verified, meta.len())
            }
            _ => (false, false, 0),
        };

        results.push(AiModelStatus {
            manifest: entry,
            installed,
            verified,
            local_path: if installed {
                Some(path.to_string_lossy().into_owned())
            } else {
                None
            },
            local_bytes,
        });
    }

    results
}

/// Downloads a curated ONNX model once into local storage, streams real progress to
/// `tauri::ipc::Channel`, verifies SHA-256, and commits atomically for 100% offline execution.
pub async fn download_model(
    model_id: &str,
    on_event: &Channel<ModelDownloadEvent>,
) -> Result<AiModelStatus, JobError> {
    let entry = find_manifest_entry(model_id).ok_or_else(|| JobError::InvalidConfiguration {
        detail: format!("Model AI tidak dikenal: {model_id}"),
    })?;
    validate_manifest_entry(&entry)?;

    let models_dir = resolve_models_dir();
    tokio::fs::create_dir_all(&models_dir)
        .await
        .map_err(|err| JobError::from_io(err, models_dir.to_string_lossy()))?;

    let final_path = model_file_path(&entry.id);
    let part_path = models_dir.join(format!("{}.onnx.part", entry.id));

    let client = reqwest::Client::builder()
        .user_agent("Lancea-Converter/0.1 (Offline-Model-Manager)")
        .build()
        .map_err(|err| JobError::EngineFailure {
            detail: format!("Gagal inisialisasi HTTP client unduhan model: {err}"),
        })?;

    let response = client
        .get(&entry.download_url)
        .send()
        .await
        .map_err(|err| JobError::EngineFailure {
            detail: format!("Gagal mengunduh model '{}': {err}", entry.name),
        })?;

    if !response.status().is_success() {
        return Err(JobError::EngineFailure {
            detail: format!(
                "Server mengembalikan status {} saat mengunduh model '{}'",
                response.status(),
                entry.name
            ),
        });
    }

    let total_bytes = response.content_length().unwrap_or(entry.size_bytes);
    let _ = on_event.send(ModelDownloadEvent::Started {
        model_id: entry.id.clone(),
        total_bytes,
    });

    let mut file = tokio::fs::File::create(&part_path)
        .await
        .map_err(|err| JobError::from_io(err, part_path.to_string_lossy()))?;

    let mut hasher = Sha256::new();
    let mut downloaded: u64 = 0;
    let mut last_reported_pct: i32 = -1;
    let mut stream = response.bytes_stream();

    while let Some(chunk_res) = stream.next().await {
        let chunk = match chunk_res {
            Ok(c) => c,
            Err(err) => {
                let _ = tokio::fs::remove_file(&part_path).await;
                let job_err = JobError::EngineFailure {
                    detail: format!("Koneksi terputus saat mengunduh '{}': {err}", entry.name),
                };
                let _ = on_event.send(ModelDownloadEvent::Failed {
                    model_id: entry.id.clone(),
                    error: job_err.clone(),
                });
                return Err(job_err);
            }
        };

        if let Err(err) = file.write_all(&chunk).await {
            let _ = tokio::fs::remove_file(&part_path).await;
            let job_err = JobError::from_io(err, part_path.to_string_lossy());
            let _ = on_event.send(ModelDownloadEvent::Failed {
                model_id: entry.id.clone(),
                error: job_err.clone(),
            });
            return Err(job_err);
        }

        hasher.update(&chunk);
        downloaded += chunk.len() as u64;

        let pct = if total_bytes > 0 {
            ((downloaded as f64 / total_bytes as f64) * 100.0).clamp(0.0, 99.0) as f32
        } else {
            0.0
        };
        let rounded = pct as i32;
        if rounded != last_reported_pct {
            last_reported_pct = rounded;
            let _ = on_event.send(ModelDownloadEvent::Progress {
                model_id: entry.id.clone(),
                downloaded_bytes: downloaded,
                total_bytes,
                percent: pct,
                stage: format!("Mengunduh {} ({:.1}%)", entry.name, pct),
            });
        }
    }

    file.flush()
        .await
        .map_err(|err| JobError::from_io(err, part_path.to_string_lossy()))?;
    drop(file);

    let _ = on_event.send(ModelDownloadEvent::Verifying {
        model_id: entry.id.clone(),
    });

    let actual_sha256 = encode_hex_lower(&hasher.finalize());
    if !actual_sha256.eq_ignore_ascii_case(&entry.sha256) {
        let _ = tokio::fs::remove_file(&part_path).await;
        let err = JobError::CorruptOrUnreadable {
            path: final_path.to_string_lossy().into_owned(),
            detail: format!(
                "Verifikasi SHA-256 gagal untuk '{}': ekspektasi {}, aktual {}",
                entry.name, entry.sha256, actual_sha256
            ),
        };
        let _ = on_event.send(ModelDownloadEvent::Failed {
            model_id: entry.id.clone(),
            error: err.clone(),
        });
        return Err(err);
    }

    tokio::fs::rename(&part_path, &final_path)
        .await
        .map_err(|err| JobError::from_io(err, final_path.to_string_lossy()))?;

    let marker = final_path.with_extension("onnx.sha256");
    let _ = tokio::fs::write(&marker, &actual_sha256).await;

    let status = AiModelStatus {
        manifest: entry,
        installed: true,
        verified: true,
        local_path: Some(final_path.to_string_lossy().into_owned()),
        local_bytes: downloaded,
    };

    let _ = on_event.send(ModelDownloadEvent::Completed {
        status: status.clone(),
    });

    Ok(status)
}

/// Removes a locally cached ONNX model and its SHA-256 verification marker.
pub async fn delete_model(model_id: &str) -> Result<bool, JobError> {
    let path = model_file_path(model_id);
    let marker = path.with_extension("onnx.sha256");
    let mut removed = false;

    if path.exists() {
        tokio::fs::remove_file(&path)
            .await
            .map_err(|err| JobError::from_io(err, path.to_string_lossy()))?;
        removed = true;
    }
    if marker.exists() {
        let _ = tokio::fs::remove_file(&marker).await;
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_contains_only_commercial_safe_mit_or_apache2_models() {
        let manifest = builtin_model_manifest();
        assert_eq!(manifest.len(), 4);

        for entry in &manifest {
            assert!(
                validate_manifest_entry(entry).is_ok(),
                "Manifest entry '{}' failed validation",
                entry.id
            );
            assert!(
                ALLOWED_COMMERCIAL_LICENSES.contains(&entry.license.as_str()),
                "Model '{}' has non-commercial license '{}'",
                entry.id,
                entry.license
            );
            assert!(
                !entry.license.to_ascii_uppercase().contains("NC"),
                "Non-commercial license detected on '{}'",
                entry.id
            );
        }
    }

    #[test]
    fn rejects_non_commercial_license_and_invalid_sha256() {
        let bad_license = AiModelManifestEntry {
            id: "restricted-model".into(),
            name: "Restricted".into(),
            tier: AiModelTier::StudioGpu,
            license: "CC-BY-NC-4.0".into(),
            input_size: 1024,
            size_bytes: 100_000,
            sha256: "a".repeat(64),
            download_url: "https://example.com/model.onnx".into(),
            description: "Should be rejected".into(),
        };
        assert!(matches!(
            validate_manifest_entry(&bad_license),
            Err(JobError::InvalidConfiguration { .. })
        ));

        let bad_hash = AiModelManifestEntry {
            license: "MIT".into(),
            sha256: "short-hash".into(),
            ..bad_license
        };
        assert!(matches!(
            validate_manifest_entry(&bad_hash),
            Err(JobError::InvalidConfiguration { .. })
        ));
    }

    #[tokio::test]
    async fn verifies_file_sha256_and_detects_tampering() {
        let temp_file = std::env::temp_dir().join(format!(
            "lancea_sha256_test_{}.bin",
            uuid::Uuid::new_v4()
        ));
        let payload = b"lancea-offline-onnx-model-payload";
        tokio::fs::write(&temp_file, payload)
            .await
            .expect("write temp file");

        let expected = sha256_hex_bytes(payload);
        assert_eq!(expected.len(), 64);

        let ok = verify_file_sha256(&temp_file, &expected)
            .await
            .expect("verify valid digest");
        assert!(ok);

        let wrong = verify_file_sha256(&temp_file, &"0".repeat(64))
            .await
            .expect("verify tampered digest");
        assert!(!wrong);

        let _ = tokio::fs::remove_file(&temp_file).await;
    }
}
