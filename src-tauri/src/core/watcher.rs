use crate::core::job::{CompressionMode, JobError};
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tokio::sync::Mutex;
use tokio_util::sync::CancellationToken;

const DEFAULT_DEBOUNCE_MS: u64 = 800;
const MAX_STABILITY_ATTEMPTS: usize = 10;

/// User-configured rule for watching a local folder and auto-converting incoming files.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchRule {
    pub id: String,
    pub folder_path: String,
    #[serde(default)]
    pub output_dir: Option<String>,
    pub preset_id: String,
    pub category: String,
    pub target_format: String,
    pub compression_mode: CompressionMode,
    #[serde(default = "default_output_suffix")]
    pub output_suffix: String,
    #[serde(default)]
    pub extensions: Vec<String>,
    #[serde(default = "default_debounce_ms")]
    pub debounce_ms: u64,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
}

fn default_output_suffix() -> String {
    "_lancea".to_string()
}

fn default_debounce_ms() -> u64 {
    DEFAULT_DEBOUNCE_MS
}

fn default_enabled() -> bool {
    true
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchRuleStatus {
    pub id: String,
    pub folder_path: String,
    pub output_dir: Option<String>,
    pub preset_id: String,
    pub category: String,
    pub target_format: String,
    pub active: bool,
}

/// Emitted to the frontend over Tauri events when a newly dropped/copied file stabilizes.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchFolderFileEvent {
    pub rule_id: String,
    pub input_path: String,
    pub output_path: String,
    pub category: String,
    pub target_format: String,
    pub compression_mode: CompressionMode,
}

struct ActiveWatch {
    rule: WatchRule,
    _watcher: RecommendedWatcher,
    cancel: CancellationToken,
}

/// Manages active filesystem watchers (`notify`) with stability debouncing and loop prevention.
pub struct WatchFolderManager {
    watchers: Arc<Mutex<HashMap<String, ActiveWatch>>>,
}

impl Default for WatchFolderManager {
    fn default() -> Self {
        Self::new()
    }
}

impl WatchFolderManager {
    pub fn new() -> Self {
        Self {
            watchers: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub async fn start_rule(
        &self,
        app: AppHandle,
        rule: WatchRule,
    ) -> Result<WatchRuleStatus, JobError> {
        let folder = Path::new(&rule.folder_path);
        let meta = tokio::fs::metadata(folder)
            .await
            .map_err(|err| JobError::from_io(err, rule.folder_path.clone()))?;
        if !meta.is_dir() {
            return Err(JobError::InvalidConfiguration {
                detail: format!("Watch path is not a directory: {}", rule.folder_path),
            });
        }

        // Stop existing watcher with the same id before replacing.
        self.stop_rule(&rule.id).await;

        let cancel = CancellationToken::new();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<PathBuf>();

        let mut watcher =
            notify::recommended_watcher(move |res: Result<Event, notify::Error>| {
                if let Ok(event) = res {
                    if matches!(
                        event.kind,
                        EventKind::Create(_) | EventKind::Modify(_)
                    ) {
                        for path in event.paths {
                            let _ = tx.send(path);
                        }
                    }
                }
            })
            .map_err(|err| JobError::EngineFailure {
                detail: format!("Failed to initialize folder watcher: {err}"),
            })?;

        watcher
            .watch(folder, RecursiveMode::NonRecursive)
            .map_err(|err| JobError::EngineFailure {
                detail: format!("Failed to watch '{}': {err}", rule.folder_path),
            })?;

        let rule_clone = rule.clone();
        let task_cancel = cancel.clone();

        tokio::spawn(async move {
            let mut inflight: HashSet<PathBuf> = HashSet::new();

            loop {
                let candidate = tokio::select! {
                    _ = task_cancel.cancelled() => break,
                    msg = rx.recv() => match msg {
                        Some(p) => p,
                        None => break,
                    }
                };

                if should_ignore_path(&candidate, &rule_clone.output_suffix, &rule_clone.extensions)
                {
                    continue;
                }

                if !inflight.insert(candidate.clone()) {
                    continue;
                }

                let debounce_ms = rule_clone.debounce_ms.clamp(300, 5000);
                let rule_inner = rule_clone.clone();
                let app_inner = app.clone();
                let cancel_inner = task_cancel.clone();

                tokio::spawn(async move {
                    let settled = wait_until_file_stable(&candidate, debounce_ms, &cancel_inner).await;
                    if let Ok(_bytes) = settled {
                        let output_path = derive_watch_output_path(
                            &candidate,
                            rule_inner.output_dir.as_deref(),
                            &rule_inner.target_format,
                            &rule_inner.output_suffix,
                        );

                        if output_path != candidate.display().to_string() {
                            let payload = WatchFolderFileEvent {
                                rule_id: rule_inner.id.clone(),
                                input_path: candidate.display().to_string(),
                                output_path,
                                category: rule_inner.category.clone(),
                                target_format: rule_inner.target_format.clone(),
                                compression_mode: rule_inner.compression_mode.clone(),
                            };
                            let _ = app_inner.emit("watch-folder-file", payload);
                        }
                    }
                });

                // Bound inflight memory for long-running sessions.
                if inflight.len() > 2048 {
                    inflight.clear();
                }
            }
        });

        let status = WatchRuleStatus {
            id: rule.id.clone(),
            folder_path: rule.folder_path.clone(),
            output_dir: rule.output_dir.clone(),
            preset_id: rule.preset_id.clone(),
            category: rule.category.clone(),
            target_format: rule.target_format.clone(),
            active: true,
        };

        let mut guard = self.watchers.lock().await;
        guard.insert(
            rule.id.clone(),
            ActiveWatch {
                rule,
                _watcher: watcher,
                cancel,
            },
        );

        Ok(status)
    }

    pub async fn stop_rule(&self, rule_id: &str) -> bool {
        let mut guard = self.watchers.lock().await;
        if let Some(active) = guard.remove(rule_id) {
            active.cancel.cancel();
            true
        } else {
            false
        }
    }

    pub async fn list_active(&self) -> Vec<WatchRuleStatus> {
        let guard = self.watchers.lock().await;
        guard
            .values()
            .map(|w| WatchRuleStatus {
                id: w.rule.id.clone(),
                folder_path: w.rule.folder_path.clone(),
                output_dir: w.rule.output_dir.clone(),
                preset_id: w.rule.preset_id.clone(),
                category: w.rule.category.clone(),
                target_format: w.rule.target_format.clone(),
                active: true,
            })
            .collect()
    }

    /// Stops all watchers cleanly on application shutdown.
    pub async fn stop_all(&self) {
        let mut guard = self.watchers.lock().await;
        for (_, active) in guard.drain() {
            active.cancel.cancel();
        }
    }
}

/// Prevents watch loops and half-written temporary file processing.
pub fn should_ignore_path(
    path: &Path,
    output_suffix: &str,
    allowed_extensions: &[String],
) -> bool {
    let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
        return true;
    };

    if file_name.starts_with('.')
        || file_name.ends_with(".lancea.part")
        || file_name.ends_with(".tmp")
        || file_name.ends_with(".crdownload")
        || file_name.ends_with(".part")
    {
        return true;
    }

    if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
        if !output_suffix.is_empty() && stem.ends_with(output_suffix) {
            return true;
        }
    }

    if !allowed_extensions.is_empty() {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !allowed_extensions
            .iter()
            .any(|allowed| allowed.eq_ignore_ascii_case(&ext))
        {
            return true;
        }
    }

    false
}

/// Debounces file copy/write completion by checking that file size (> 0) remains
/// unchanged across `debounce_ms` and that read-open succeeds.
pub async fn wait_until_file_stable(
    path: &Path,
    debounce_ms: u64,
    cancel: &CancellationToken,
) -> Result<u64, JobError> {
    let delay = Duration::from_millis(debounce_ms.clamp(100, 5000));
    let mut previous_size: Option<u64> = None;

    for _ in 0..MAX_STABILITY_ATTEMPTS {
        if cancel.is_cancelled() {
            return Err(JobError::Cancelled);
        }

        if let Ok(meta) = tokio::fs::metadata(path).await {
            if meta.is_file() {
                let len = meta.len();
                if len > 0 && previous_size == Some(len) {
                    if tokio::fs::File::open(path).await.is_ok() {
                        return Ok(len);
                    }
                }
                previous_size = Some(len);
            }
        }

        tokio::select! {
            _ = cancel.cancelled() => return Err(JobError::Cancelled),
            _ = tokio::time::sleep(delay) => {}
        }
    }

    Err(JobError::CorruptOrUnreadable {
        path: path.display().to_string(),
        detail: "Watched file did not stabilize within debounce window".into(),
    })
}

pub fn derive_watch_output_path(
    input_path: &Path,
    output_dir: Option<&str>,
    target_format: &str,
    output_suffix: &str,
) -> String {
    let stem = input_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("output");
    let ext = target_format.trim_start_matches('.').to_ascii_lowercase();
    let suffix = if output_suffix.is_empty() {
        "_lancea"
    } else {
        output_suffix
    };
    let out_name = format!("{stem}{suffix}.{ext}");

    let target_dir = output_dir
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| input_path.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));

    target_dir.join(out_name).display().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_temp_suffix_and_unmatched_extensions() {
        let allowed = vec!["png".to_string(), "jpg".to_string()];

        assert!(should_ignore_path(
            Path::new("photo.png.lancea.part"),
            "_lancea",
            &allowed
        ));
        assert!(should_ignore_path(
            Path::new("photo_lancea.webp"),
            "_lancea",
            &allowed
        ));
        assert!(should_ignore_path(
            Path::new(".DS_Store"),
            "_lancea",
            &allowed
        ));
        assert!(should_ignore_path(
            Path::new("notes.txt"),
            "_lancea",
            &allowed
        ));
        assert!(!should_ignore_path(
            Path::new("incoming.png"),
            "_lancea",
            &allowed
        ));
    }

    #[tokio::test]
    async fn stability_check_accepts_settled_file() {
        let tmp = std::env::temp_dir().join(format!("lancea-watch-test-{}.bin", uuid::Uuid::new_v4()));
        tokio::fs::write(&tmp, b"settled-payload")
            .await
            .expect("write temp file");

        let cancel = CancellationToken::new();
        let len = wait_until_file_stable(&tmp, 100, &cancel)
            .await
            .expect("settled file should stabilize");
        assert_eq!(len, 15);

        let _ = tokio::fs::remove_file(&tmp).await;
    }
}
