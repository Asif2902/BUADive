//! Per-user, pinned voice pack. Download to staging and verify before publishing.
use anyhow::{Context, Result, ensure};
use buadive_core::{SpeechModel, VoiceConfig};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use tokio::io::AsyncWriteExt;

type PinnedFile = (&'static str, &'static str, u64, &'static str);
const RUNTIME: [PinnedFile; 3] = [
    ("speech.whl", "https://files.pythonhosted.org/packages/c1/f5/ec28c26e2b922bf108620beff7526b222820f6ed9608ab3216de38f7cb8f/transcribe_cpp_native-0.6.0-py3-none-win_amd64.whl", 18283895, "962831b15077339d2b2fbf3a70d8ade163e67941577f5ffbee3797e5a7d20d4f"),
    ("runtime.whl", "https://files.pythonhosted.org/packages/a9/3e/27039badc39a1b01628b6b40b1ff1bf4a886e6dfb2f311c483606b7c86f7/onnxruntime-1.32.0-cp312-cp312-win_amd64.whl", 16698767, "efe7456952c243a05a53d5b8732953625144642c2f3989094277f6217f0c0c40"),
    ("silero_vad.onnx", "https://raw.githubusercontent.com/snakers4/silero-vad/v6.3/src/silero_vad/data/silero_vad.onnx", 2204103, "f6f4407b41e05e277e7f5cfd9b9ae957b1dfe763c6076a934734c0b448e09b31"),
];

fn model_file(model: SpeechModel) -> PinnedFile {
    match model {
        SpeechModel::Nemotron => (
            model.file_name(),
            "https://huggingface.co/handy-computer/nemotron-speech-streaming-en-0.6b-gguf/resolve/7df420cc3fb915a3b334560dac712af44fc41ef5/nemotron-speech-streaming-en-0.6b-Q8_0.gguf",
            729650176,
            "90d8c89714cd31efc88be62a40c6b2bea57e0cc2063af1ffe2c28f1a228ca110",
        ),
        SpeechModel::Moonshine => (model.file_name(), "https://huggingface.co/handy-computer/moonshine-streaming-medium-gguf/resolve/56302cde2ae162d1357a833d91775bcd06e91e1b/moonshine-streaming-medium-Q8_0.gguf", 295793568, "f7c9564249b508f6012927ec4f9e536087da53a7047f858ca9975bea5f75299e"),
        SpeechModel::GigaAm => (model.file_name(), "https://huggingface.co/handy-computer/gigaam-v4-e2e-rnnt-gguf/resolve/442d9ac7b0e71f6db48ad8021600a51bf48509c8/gigaam-v4-e2e-rnnt-Q8_0.gguf", 255076352, "debd6179b9948beba5c60c0944285e577f732610dd50dee1233884e4b46e3e29"),
    }
}

/// Download size in MiB, with or without the speech runtime.
pub fn download_mib(model: SpeechModel, runtime_ready: bool) -> u64 {
    let runtime = if runtime_ready { 0 } else { RUNTIME.iter().map(|f| f.2).sum() };
    (model_file(model).2 + runtime + (1 << 19)) >> 20
}

pub fn folder() -> Result<PathBuf> {
    Ok(PathBuf::from(std::env::var_os("LOCALAPPDATA").context("Missing local application folder")?)
        .join("BUADive-Computer").join("voice-0.6"))
}

pub fn models_folder() -> Result<PathBuf> {
    Ok(PathBuf::from(std::env::var_os("LOCALAPPDATA").context("Missing local application folder")?)
        .join("BUADive-Computer").join("models"))
}

pub fn configure(cfg: &mut VoiceConfig, dir: &Path, model: SpeechModel) {
    cfg.enabled = true;
    cfg.transcribe_dll_path = dir.join("transcribe.dll").to_string_lossy().into_owned();
    cfg.stt_model_path = dir.join(model.file_name()).to_string_lossy().into_owned();
    cfg.vad_model_path = dir.join("silero_vad.onnx").to_string_lossy().into_owned();
}

pub fn runtime_ready(cfg: &VoiceConfig) -> bool {
    let vad = Path::new(&cfg.vad_model_path);
    Path::new(&cfg.transcribe_dll_path).is_file()
        && vad.is_file()
        && buadive_voice::silero::find_onnxruntime_dll(vad).is_some()
}

fn client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .https_only(true)
        .connect_timeout(std::time::Duration::from_secs(15))
        .read_timeout(std::time::Duration::from_secs(45))
        .build()?)
}

// A portable build can carry the original, compressed downloads next to it.
// Never load a DLL from the cache. Hash the exact bytes written to staging.
fn copy_cached(cache: &Path, stage: &Path, (name, _, size, hash): PinnedFile) -> Result<bool> {
    use std::io::{Read, Write};

    let source = cache.join(name);
    let Ok(meta) = source.symlink_metadata() else { return Ok(false) };
    if !meta.is_file() || meta.len() != size {
        return Ok(false);
    }
    let Ok(mut input) = std::fs::File::open(source) else { return Ok(false) };
    let mut output = std::fs::File::create(stage)?;
    let mut buf = vec![0; 256 * 1024];
    let mut digest = Sha256::new();
    let mut count = 0;
    loop {
        let n = input.read(&mut buf)?;
        if n == 0 { break; }
        count += n as u64;
        if count > size { return Ok(false); }
        digest.update(&buf[..n]);
        output.write_all(&buf[..n])?;
    }
    Ok(count == size && format!("{:x}", digest.finalize()) == hash)
}

async fn stage_file(
    client: &reqwest::Client,
    pinned: PinnedFile,
    stage: &Path,
    mut progress: impl FnMut(u64),
) -> Result<()> {
    let (name, url, size, hash) = pinned;
    if let Some(cache) = std::env::current_exe().ok()
        .and_then(|exe| exe.parent().map(|p| p.join("voice-cache")))
    {
        let dest = stage.to_owned();
        if tokio::task::spawn_blocking(move || copy_cached(&cache, &dest, pinned)).await?? {
            progress(size);
            return Ok(());
        }
    }

    let mut response = client.get(url).send().await?.error_for_status()?;
    let mut file = tokio::io::BufWriter::with_capacity(256 * 1024, tokio::fs::File::create(stage).await?);
    let mut digest = Sha256::new();
    let mut count = 0u64;
    while let Some(bytes) = response.chunk().await? {
        count += bytes.len() as u64;
        ensure!(count <= size, "Unexpected size for {name}");
        digest.update(&bytes);
        file.write_all(&bytes).await?;
        progress(count);
    }
    file.flush().await?;
    ensure!(
        count == size && format!("{:x}", digest.finalize()) == hash,
        "Could not verify {name}. Retry the download."
    );
    Ok(())
}

/// Install only the pinned speech model when the runtime is already available.
pub async fn download_model(model: SpeechModel, mut progress: impl FnMut(u8)) -> Result<PathBuf> {
    let dir = models_folder()?;
    tokio::fs::create_dir_all(&dir).await?;
    let pinned = model_file(model);
    let (name, _, size, _) = pinned;
    let stage = dir.join(format!("{name}.part"));
    let dest = dir.join(name);
    let mut percent = 0;
    stage_file(&client()?, pinned, &stage, |count| {
        let current = (count * 100 / size) as u8;
        if current != percent {
            progress(current);
            percent = current;
        }
    }).await?;
    tokio::fs::rename(stage, &dest).await?;
    Ok(dest)
}

fn unpack(archive: &Path, root: &Path) -> Result<()> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(archive)?)?;
    zip.validate_header_consistency()?;
    for i in 0..zip.len() {
        let mut file = zip.by_index(i)?;
        if !file.is_file() || file.is_symlink() { continue; }
        let Some(path) = file.enclosed_name() else { continue };
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
        if name == "onnxruntime.dll" || name == "transcribe.dll"
            || (name.starts_with("ggml") && name.ends_with(".dll")) {
            std::io::copy(&mut file, &mut std::fs::File::create(root.join(name))?)?;
        }
    }
    Ok(())
}

pub async fn download(dir: &Path, model: SpeechModel, mut progress: impl FnMut(u8)) -> Result<()> {
    let client = client()?;
    tokio::fs::create_dir_all(dir).await?;
    let files = RUNTIME.into_iter().chain([model_file(model)]);
    let total = files.clone().map(|f| f.2).sum::<u64>();
    let mut received = 0;
    let mut percent = 0;
    for pinned in files {
        let (name, _, size, _) = pinned;
        let stage = dir.join(format!("{name}.part"));
        stage_file(&client, pinned, &stage, |count| {
            let current = ((received + count) * 100 / total) as u8;
            if current != percent {
                progress(current);
                percent = current;
            }
        }).await?;
        if name.ends_with(".whl") {
            let (source, root) = (stage.clone(), dir.to_owned());
            tokio::task::spawn_blocking(move || unpack(&source, &root)).await??;
            tokio::fs::remove_file(stage).await?;
        } else {
            tokio::fs::rename(stage, dir.join(name)).await?;
        }
        received += size;
    }
    for name in ["transcribe.dll", "onnxruntime.dll", "ggml.dll", "ggml-cpu-x64.dll"] {
        ensure!(dir.join(name).is_file(), "Missing {name} in voice pack");
    }
    Ok(())
}

#[tokio::test]
#[ignore = "Installs the default Windows speech pack from cache or download (731 MiB)"]
async fn verify_voice_pack() -> Result<()> {
    let path = std::env::temp_dir().join(format!("buadive-voice-test-{}", buadive_core::Uuid::new_v4()));
    std::fs::create_dir(&path)?;
    let model = SpeechModel::default();
    let result = download(&path, model, |p| if p % 10 == 0 { println!("{p}%"); }).await
        .and_then(|()| check_pack(&path, model));
    // The loaded runtime may keep DLLs mapped until this test process exits.
    // Release the large model even in that case.
    let _ = std::fs::remove_file(path.join(model.file_name()));
    let _ = std::fs::remove_dir_all(&path);
    result
}

#[cfg(test)]
fn check_pack(path: &Path, model: SpeechModel) -> Result<()> {
    let mut cfg = VoiceConfig::default();
    configure(&mut cfg, path, model);
    let engine = buadive_voice::TranscribeEngine::load(Path::new(&cfg.transcribe_dll_path),
        Path::new(&cfg.stt_model_path), 2, false)?;
    println!("Loaded {} with transcribe {}", engine.model_label(), engine.version());
    drop(engine);
    let vad = buadive_voice::VadEngine::load_or_fallback(Path::new(&cfg.vad_model_path), 512, 32);
    assert_eq!(vad.label(), "Silero Neural VAD");
    Ok(())
}


#[test]
#[ignore = "Requires a local BUA_DIVE_TEST_PACK directory"]
fn verify_existing_pack() -> Result<()> {
    let path = PathBuf::from(std::env::var("BUA_DIVE_TEST_PACK")?);
    let mut checked = false;
    for model in SpeechModel::ALL {
        if path.join(model.file_name()).is_file() {
            check_pack(&path, model)?;
            checked = true;
        }
    }
    ensure!(checked, "No speech model in BUA_DIVE_TEST_PACK");
    Ok(())
}

#[test]
fn cached_voice_files_must_match_the_exact_pin() -> Result<()> {
    let dir = std::env::temp_dir().join(format!("buadive-cache-{}", buadive_core::Uuid::new_v4()));
    std::fs::create_dir(&dir)?;
    let pinned = (
        "test.whl", "https://example.test/test.whl", 3,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
    );
    let stage = dir.join("test.whl.part");
    let file = dir.join(pinned.0);
    assert!(!copy_cached(&dir, &stage, pinned)?);
    for bytes in ["", "abcd", "abc", "abx"] {
        std::fs::write(&file, bytes)?;
        assert_eq!(copy_cached(&dir, &stage, pinned)?, bytes == "abc");
        if bytes == "abc" {
            assert_eq!(std::fs::read(&stage)?, b"abc");
        }
    }
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn voice_wheel_only_unpacks_regular_runtime_files() -> Result<()> {
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    let dir = std::env::temp_dir().join(format!("buadive-wheel-{}", buadive_core::Uuid::new_v4()));
    std::fs::create_dir(&dir)?;
    let path = dir.join("fixture.whl");
    let mut wheel = zip::ZipWriter::new(std::fs::File::create(&path)?);
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for name in [
        "package/_native/transcribe.dll",
        "package/_native/ggml-cpu-x64.dll",
        "onnxruntime/capi/onnxruntime.dll",
        "package/unrelated.dll",
        "package/setup.exe",
    ] {
        wheel.start_file(name, options)?;
        wheel.write_all(name.as_bytes())?;
    }
    wheel.add_symlink("package/ggml-link.dll", "transcribe.dll", options)?;
    drop(wheel.finish()?);
    unpack(&path, &dir)?;
    assert_eq!(std::fs::read_dir(&dir)?.count(), 4);
    for name in ["transcribe.dll", "ggml-cpu-x64.dll", "onnxruntime.dll"] {
        assert!(std::fs::read_to_string(dir.join(name))?.ends_with(name));
    }
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn every_speech_model_has_a_pinned_download() {
    for model in SpeechModel::ALL {
        let (name, url, size, hash) = model_file(model);
        assert!(url.starts_with("https://huggingface.co/") && url.ends_with(name) && !url.contains("/main/"));
        assert!(size > 100 << 20 && hash.len() == 64);
        assert_eq!(SpeechModel::from_path(name), model);
    }
    assert_eq!(download_mib(SpeechModel::Nemotron, false), 731);
    assert_eq!(download_mib(SpeechModel::Nemotron, true), 696);
    assert_eq!(download_mib(SpeechModel::Moonshine, true), 282);
    assert_eq!(download_mib(SpeechModel::GigaAm, true), 243);
}
