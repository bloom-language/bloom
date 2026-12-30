//! Shared setup for the native host build and the explicit Cargo task.
use anyhow::{Context, Result, bail, ensure};
use sha2::{Digest, Sha256};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::Command,
};

const TARGET: &str = "wasm32-wasip2";
const VERSION: &str = "35.0";
const RELEASE: &str = "https://github.com/WebAssembly/wasi-sdk/releases/download/wasi-sdk-35";

// SHA-256 digests of the upstream release archives.
fn archive(os: &str, arch: &str) -> Result<(String, &'static str)> {
    let digest = match (os, arch) {
        ("macos", "aarch64") => "257b6c4cf1fa06006418c59e7c53a5ccf7d7020a8f18698ddef5550c17db3109",
        ("macos", "x86_64") => "6499bc021cfe4d9130505ea54e3fa2334c994db8839051fb400eefbbe55f3b52",
        ("linux", "aarch64") => "9f80f1cf1a9fcbcd205a9ac1f0a73b3e979b1f21a91838969429a4fd6401c76d",
        ("linux", "x86_64") => "92848e3c1e3ba924d88489232ab916af7e7ff143ae9dd5f0e437ee0ba4e88d72",
        ("linux", "riscv64") => "d05bf40ae35a65ff1261b5b294145477ea5bcbd8f3dcce648e901eb0d03e7e31",
        ("windows", "aarch64") => {
            "954213d3a1dd008ae82d0b028a1721f51dc1dd4c41b1ec12595b8c7ebff4e7c5"
        }
        ("windows", "x86_64") => "1b7b1a913800d15a033e70ec0d2ea5809023e683e08d0d57fd88c752545935ab",
        _ => bail!("No pinned WASI SDK for {arch}-{os}. Set WASI_SDK_PATH to an installed SDK."),
    };
    let cpu = if arch == "aarch64" { "arm64" } else { arch };
    Ok((format!("wasi-sdk-{VERSION}-{cpu}-{os}.tar.gz"), digest))
}

fn run(command: &mut Command) -> Result<()> {
    let status = command
        .status()
        .with_context(|| format!("Starting {command:?}"))?;
    ensure!(status.success(), "{command:?} exited with {status}");
    Ok(())
}

fn allow_download(tool: &str) -> Result<()> {
    ensure!(
        env::var("CARGO_NET_OFFLINE").as_deref() != Ok("true"),
        "{tool} is missing. Run cargo xtask setup with network access."
    );
    Ok(())
}

fn rust_target() -> Result<()> {
    let output = Command::new(env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
        .args(["--print", "target-libdir", "--target", TARGET])
        .output()
        .context("Checking the Rust Wasm target")?;
    ensure!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let dir = Path::new(std::str::from_utf8(&output.stdout)?.trim());
    if !dir.is_dir() {
        allow_download(TARGET)?;
        run(Command::new("rustup").args(["target", "add", TARGET]))?;
        ensure!(
            dir.is_dir(),
            "Install {TARGET} for the active Rust compiler"
        );
    }
    Ok(())
}

fn installed(path: &Path) -> bool {
    path.join("bin")
        .join(format!("clang{}", env::consts::EXE_SUFFIX))
        .is_file()
        && path.join("share/wasi-sysroot/include/stdio.h").is_file()
}

fn verify(path: &Path, expected: &str) -> Result<()> {
    let mut sha = Sha256::new();
    io::copy(&mut fs::File::open(path)?, &mut sha)?;
    ensure!(
        format!("{:x}", sha.finalize()) == expected,
        "WASI SDK checksum mismatch. Refusing to unpack."
    );
    Ok(())
}

fn install(path: &Path) -> Result<()> {
    let (filename, digest) = archive(env::consts::OS, env::consts::ARCH)?;
    allow_download("WASI SDK")?;
    let cache = path.parent().context("Missing SDK cache directory")?;
    fs::create_dir_all(cache)?;
    let lock = fs::File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(cache.join("setup.lock"))?;
    lock.lock()?;
    if installed(path) {
        return Ok(());
    }
    ensure!(
        !path.exists(),
        "Incomplete WASI SDK in {}. Move it aside and rerun cargo xtask setup.",
        path.display()
    );
    let stage = tempfile::tempdir_in(cache)?;
    let archive = stage.path().join(&filename);
    eprintln!("Downloading {filename}");
    run(Command::new("curl")
        .args([
            "--fail",
            "--location",
            "--silent",
            "--show-error",
            "--retry",
            "2",
            "--proto",
            "=https",
            "--output",
        ])
        .arg(&archive)
        .arg(format!("{RELEASE}/{filename}")))?;
    verify(&archive, digest)?;
    run(Command::new("tar")
        .arg("-xzf")
        .arg(&archive)
        .arg("-C")
        .arg(stage.path()))?;
    let extracted = stage.path().join(filename.trim_end_matches(".tar.gz"));
    ensure!(
        installed(&extracted),
        "Missing compiler or sysroot in {filename}"
    );
    fs::rename(extracted, path)?;
    Ok(())
}

pub fn setup() -> Result<PathBuf> {
    let cache = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join(".bloom-tools")
        .join(format!("wasi-sdk-{VERSION}"));
    let path = env::var_os("WASI_SDK_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|| cache.clone());
    if !installed(&path) {
        ensure!(
            path == cache,
            "Invalid WASI_SDK_PATH at {}. Set it to the SDK root or unset it for automatic setup.",
            path.display()
        );
        install(&path)?;
    }
    rust_target()?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn host_architecture_selects_the_release_asset() {
        assert_eq!(
            archive("macos", "aarch64").unwrap().0,
            "wasi-sdk-35.0-arm64-macos.tar.gz"
        );
        assert_eq!(
            archive("linux", "x86_64").unwrap().0,
            "wasi-sdk-35.0-x86_64-linux.tar.gz"
        );
        assert!(archive("unknown", "unknown").is_err());
    }
    #[test]
    fn corrupt_archive_is_rejected_before_extraction() -> Result<()> {
        let file = tempfile::NamedTempFile::new()?;
        fs::write(file.path(), b"broken")?;
        assert!(verify(file.path(), archive("linux", "x86_64")?.1).is_err());
        Ok(())
    }
}
