//! Speech model registry and downloader.
//!
//! This is the ONLY module allowed to make network requests, and only when the
//! user presses "Download". Every file is checked against its SHA-256 before use.

use anyhow::{anyhow, bail, Context, Result};
use futures_util::StreamExt;
use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::io::AsyncWriteExt;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    pub engine: String,
    pub file: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
    pub english_only: bool,
    pub speed: String,
    pub accuracy: String,
    pub notes: String,
    pub license: String,
}

static REGISTRY: Lazy<Vec<ModelInfo>> =
    Lazy::new(|| serde_json::from_str(include_str!("registry.json")).expect("registry.json is valid"));

pub fn registry() -> &'static [ModelInfo] {
    &REGISTRY
}

pub fn find(id: &str) -> Option<&'static ModelInfo> {
    REGISTRY.iter().find(|m| m.id == id)
}

pub fn model_path(models_dir: &Path, model: &ModelInfo) -> PathBuf {
    models_dir.join(&model.file)
}

pub fn is_installed(models_dir: &Path, model: &ModelInfo) -> bool {
    std::fs::metadata(model_path(models_dir, model))
        .map(|m| m.len() == model.size)
        .unwrap_or(false)
}

pub fn delete(models_dir: &Path, model: &ModelInfo) -> Result<()> {
    let p = model_path(models_dir, model);
    if p.exists() {
        std::fs::remove_file(p)?;
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
pub struct Progress {
    pub id: String,
    pub downloaded: u64,
    pub total: u64,
}

/// Download a model, verifying its checksum. `on_progress` is called often;
/// set `cancel` to stop early.
pub async fn download<F>(models_dir: &Path, model: &ModelInfo, cancel: Arc<AtomicBool>, on_progress: F) -> Result<PathBuf>
where
    F: Fn(Progress),
{
    tokio::fs::create_dir_all(models_dir).await?;
    let final_path = model_path(models_dir, model);
    let part = models_dir.join(format!("{}.part", model.file));

    let client = reqwest::Client::builder()
        .user_agent(concat!("Spenmanship/", env!("CARGO_PKG_VERSION")))
        .build()?;
    let resp = client
        .get(&model.url)
        .send()
        .await
        .context("Could not reach the download server. Check your internet connection.")?;
    if !resp.status().is_success() {
        bail!("Download failed: the server answered {}", resp.status());
    }
    let total = resp.content_length().unwrap_or(model.size);

    let mut file = tokio::fs::File::create(&part).await?;
    let mut hasher = Sha256::new();
    let mut downloaded = 0u64;
    let mut last_report = 0u64;
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        if cancel.load(Ordering::Relaxed) {
            drop(file);
            let _ = tokio::fs::remove_file(&part).await;
            bail!("Download cancelled");
        }
        let chunk = chunk.context("The download was interrupted")?;
        hasher.update(&chunk);
        file.write_all(&chunk).await?;
        downloaded += chunk.len() as u64;
        if downloaded - last_report >= 1 << 20 || downloaded == total {
            last_report = downloaded;
            on_progress(Progress { id: model.id.clone(), downloaded, total });
        }
    }
    file.flush().await?;
    drop(file);

    let digest = hex::encode(hasher.finalize());
    if !digest.eq_ignore_ascii_case(&model.sha256) {
        let _ = tokio::fs::remove_file(&part).await;
        return Err(anyhow!(
            "The downloaded file failed its safety check (SHA-256 mismatch) and was deleted. Please try again."
        ));
    }
    tokio::fs::rename(&part, &final_path).await?;
    Ok(final_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_is_well_formed() {
        assert!(!registry().is_empty());
        for m in registry() {
            assert_eq!(m.sha256.len(), 64, "{} needs a SHA-256", m.id);
            assert!(m.url.starts_with("https://"), "{} must download over HTTPS", m.id);
            assert!(m.size > 0);
        }
    }

    /// Spec §5: no network calls except user-started model downloads.
    /// Fails if any other source file starts using an HTTP client.
    #[test]
    fn only_the_model_downloader_uses_the_network() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut offenders = Vec::new();
        visit(&src, &mut |path, text| {
            let in_models = path.components().any(|c| c.as_os_str() == "models");
            let net = ["reqwest", "hyper::", "ureq", "TcpStream", "UdpSocket", "isahc", "surf::"];
            if !in_models && net.iter().any(|n| text.contains(n)) {
                offenders.push(path.display().to_string());
            }
        });
        assert!(offenders.is_empty(), "network code outside src/models: {offenders:?}");
    }

    fn visit(dir: &Path, f: &mut dyn FnMut(&Path, &str)) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let p = entry.path();
            if p.is_dir() {
                visit(&p, f);
            } else if p.extension().is_some_and(|e| e == "rs") {
                f(&p, &std::fs::read_to_string(&p).unwrap());
            }
        }
    }
}
