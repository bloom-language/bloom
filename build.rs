fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=build.rs");
    for key in ["WASI_SDK_PATH", "BLOOM_SKIP_SETUP", "CARGO_NET_OFFLINE"] {
        println!("cargo:rerun-if-env-changed={key}");
    }
    if std::env::var("BLOOM_SKIP_SETUP").as_deref() == Ok("1") {
        return Ok(());
    }
    // Call the library directly. Starting another Cargo build here would
    // deadlock on the workspace target lock.
    let sdk = xtask::setup()?;
    println!("cargo:rerun-if-changed={}", sdk.join("bin").display());
    println!("cargo:rustc-env=BLOOM_WASI_SDK={}", sdk.display());
    Ok(())
}
