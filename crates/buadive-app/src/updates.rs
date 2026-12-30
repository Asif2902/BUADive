//! Stable public GitHub releases only. A release must carry GitHub's asset digest.
use crate::package::{self, ASSET};
use anyhow::{Context, Result, ensure};
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    sync::{OnceLock, atomic::{AtomicBool, Ordering}},
    time::Duration,
};
use tokio::io::AsyncWriteExt;

const REPO: &str = "AliSharjeell/BUADive";
const LIMIT: u64 = 128 * 1024 * 1024;

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    digest: Option<String>,
}

#[derive(Clone)]
pub struct Candidate {
    pub version: Version,
    url: String,
    size: u64,
    hash: String,
}

/// Setup installs to a fixed per-user location. A portable executable can never
/// be replaced by that installer, so it must not stage releases on every launch.
fn installed_copy(exe: &Path, target: &Path) -> bool {
    exe == target || matches!(
        (exe.canonicalize(), target.canonicalize()),
        (Ok(a), Ok(b)) if a == b
    )
}

pub fn automatic() -> bool {
    static INSTALLED: OnceLock<bool> = OnceLock::new();
    *INSTALLED.get_or_init(|| match (std::env::current_exe(), package::installed_path()) {
        (Ok(exe), Ok(target)) => installed_copy(&exe, &target),
        _ => false,
    })
}

pub fn initial_status() -> String {
    if automatic() { "Automatic updates enabled" } else { "Portable build · Manual updates" }.into()
}

pub enum Update {
    Status(String),
    Available(Candidate),
}
fn candidate(rel: Release) -> Result<Option<Candidate>> {
    if rel.draft || rel.prerelease {
        return Ok(None);
    }
    let version = Version::parse(rel.tag_name.strip_prefix('v').unwrap_or(&rel.tag_name))?;
    if !version.pre.is_empty()
        || !version.build.is_empty()
        || version <= Version::parse(env!("CARGO_PKG_VERSION"))?
    {
        return Ok(None);
    }
    let asset = rel
        .assets
        .into_iter()
        .find(|a| a.name == ASSET)
        .context("Release has no Windows installer")?;
    ensure!(
        (1..=LIMIT).contains(&asset.size),
        "Unexpected installer size"
    );
    let hash = asset
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
        .context("No GitHub SHA-256 digest")?;
    ensure!(
        hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()),
        "Invalid installer digest"
    );
    Ok(Some(Candidate {
        version,
        url: format!(
            "https://github.com/{REPO}/releases/download/{}/{ASSET}",
            rel.tag_name
        ),
        size: asset.size,
        hash: hash.to_ascii_lowercase(),
    }))
}
struct Pending {
    file: PathBuf,
    hash: String,
    version: Version,
}
static PENDING: parking_lot::Mutex<Option<Pending>> = parking_lot::Mutex::new(None);
static RESTART: AtomicBool = AtomicBool::new(false);

enum Plan {
    Finish(Update),
    Download(Candidate),
}

fn plan(next: Option<Candidate>, automatic: bool) -> Plan {
    match next {
        None => Plan::Finish(Update::Status("Up to date".into())),
        Some(release) if !automatic => Plan::Finish(Update::Available(release)),
        Some(release) => Plan::Download(release),
    }
}

pub async fn check(requested_download: Option<Candidate>) -> Result<Update> {
    static LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _guard = LOCK.lock().await;
    if let Some(p) = PENDING.lock().as_ref() {
        return Ok(Update::Status(format!("Version {} ready", p.version)));
    }
    let client = reqwest::Client::builder()
        .https_only(true)
        .user_agent(concat!("BUA-Dive/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(120))
        .build()?;
    let next = if let Some(explicit) = requested_download {
        explicit
    } else {
        let response = client
            .get(format!("https://api.github.com/repos/{REPO}/releases/latest"))
            .timeout(Duration::from_secs(15))
            .send()
            .await?;
        if response.status() == 404 {
            return Ok(Update::Status("No public release yet".into()));
        }
        match plan(candidate(response.error_for_status()?.json().await?)?, automatic()) {
            Plan::Download(next) => next,
            Plan::Finish(status) => return Ok(status),
        }
    };
    let dir = package::installed_path()?.parent().unwrap().join("Updates");
    tokio::fs::create_dir_all(&dir).await?;
    let file = dir.join(format!("{}.download", buadive_core::Uuid::new_v4()));
    let mut response = client.get(next.url).send().await?.error_for_status()?;
    // Never publish an interrupted transfer as a ready update.
    struct PartialFile(Option<PathBuf>);
    impl Drop for PartialFile {
        fn drop(&mut self) {
            if let Some(path) = &self.0 {
                let _ = std::fs::remove_file(path);
            }
        }
    }
    let created = tokio::fs::File::create_new(&file).await?;
    let mut partial = PartialFile(Some(file.clone()));
    let mut out = created;
    let mut sha = Sha256::new();
    let mut size = 0;
    while let Some(chunk) = response.chunk().await? {
        size += chunk.len() as u64;
        ensure!(size <= next.size, "Unexpected response size");
        sha.update(&chunk);
        out.write_all(&chunk).await?;
    }
    out.flush().await?;
    drop(out);
    ensure!(
        size == next.size && format!("{:x}", sha.finalize()) == next.hash,
        "Update verification failed"
    );
    let label = format!("Version {} ready", next.version);
    *PENDING.lock() = Some(Pending {
        file,
        hash: next.hash,
        version: next.version,
    });
    partial.0 = None;
    Ok(Update::Status(label))
}

pub fn ready() -> bool {
    PENDING.lock().is_some()
}
pub fn restart() {
    RESTART.store(true, Ordering::Release);
}
pub fn finish() -> Result<()> {
    let Some(next) = PENDING.lock().take() else {
        return Ok(());
    };
    let target = package::installed_path()?;
    let installed = automatic();
    let restart = RESTART.load(Ordering::Acquire);
    if !installed && !restart {
        let _ = std::fs::remove_file(next.file);
        return Ok(());
    }
    if !installed {
        verify_file(&next.file, &next.hash)?;
        package::setup(&next.file, true)?;
        let _ = std::fs::remove_file(next.file);
        return Ok(());
    }
    replace_image(&target, &next.file, &next.hash, restart)
}

fn replace_image(
    target: &std::path::Path,
    staged: &std::path::Path,
    hash: &str,
    restart: bool,
) -> Result<()> {
    verify_file(staged, hash)?;
    // Rename our own image on exit. Never overwrite another running application.
    let backup = target.with_extension("previous.exe");
    std::fs::rename(target, &backup)?;
    if let Err(err) = std::fs::rename(staged, target) {
        std::fs::rename(&backup, target)?;
        return Err(err.into());
    }
    if restart {
        if let Err(err) = package::launch_app(target)
        {
            std::fs::rename(&backup, target)?;
            return Err(err.into());
        }
    }
    Ok(())
}

#[test]
fn portable_checks_do_not_stage_unrequested_installs() {
    let target = Path::new(r"C:\Local\Programs\BUA Dive\buadive.exe");
    assert!(installed_copy(target, target));
    assert!(!installed_copy(Path::new(r"C:\Portable\buadive.exe"), target));
    let next = || Candidate {
        version: Version::new(99, 0, 0),
        url: "https://example.test/release".into(),
        size: 5,
        hash: "a".repeat(64),
    };
    assert!(matches!(plan(Some(next()), false), Plan::Finish(Update::Available(_))));
    assert!(matches!(plan(Some(next()), true), Plan::Download(_)));
    assert!(matches!(plan(None, false), Plan::Finish(Update::Status(_))));
    assert!(matches!(plan(None, true), Plan::Finish(Update::Status(_))));
}

#[test]
fn stable_upgrades_require_matching_asset_and_digest() -> Result<()> {
    let release = |tag: &str| Release {
        tag_name: tag.into(),
        draft: false,
        prerelease: false,
        assets: vec![Asset {
            name: ASSET.into(),
            size: 5,
            digest: Some(format!("sha256:{}", "a".repeat(64))),
        }],
    };
    assert!(candidate(release("v0.0.1"))?.is_none());
    assert!(candidate(release("v99.0.0-beta.1"))?.is_none());
    assert!(candidate(release(env!("CARGO_PKG_VERSION")))?.is_none());
    assert!(
        candidate(release("v99.0.0"))?
            .unwrap()
            .url
            .ends_with("/v99.0.0/BUA-Dive-Setup.exe")
    );
    let mut bad = release("v99.0.0");
    bad.assets[0].digest = None;
    assert!(candidate(bad).is_err());
    assert!(candidate(release("../other")).is_err());
    Ok(())
}

fn verify_file(file: &std::path::Path, expected: &str) -> Result<()> {
    let mut input = std::fs::File::open(file)?;
    let mut hash = Sha256::new();
    std::io::copy(&mut input, &mut hash)?;
    ensure!(
        format!("{:x}", hash.finalize()) == expected,
        "Update changed after download"
    );
    Ok(())
}

#[test]
fn update_rejects_tampering_and_restores_unlaunchable_replacements() -> Result<()> {
    let root = std::env::temp_dir().join(format!("bua-swap-{}", std::process::id()));
    std::fs::create_dir(&root)?;
    let current = root.join("buadive.exe");
    let staged = root.join("release.download");
    let hash = format!("{:x}", Sha256::digest(b"next"));
    std::fs::write(&current, b"original")?;
    std::fs::write(&staged, b"corrupt")?;
    assert!(replace_image(&current, &staged, &hash, false).is_err());
    assert_eq!(std::fs::read(&current)?, b"original");
    std::fs::write(&staged, b"next")?;
    assert!(replace_image(&current, &staged, &hash, true).is_err());
    assert_eq!(std::fs::read(&current)?, b"original");
    std::fs::write(&staged, b"next")?;
    replace_image(&current, &staged, &hash, false)?;
    assert_eq!(std::fs::read(&current)?, b"next");
    std::fs::remove_dir_all(root)?;
    Ok(())
}
