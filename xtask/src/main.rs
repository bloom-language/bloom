fn main() -> anyhow::Result<()> {
    anyhow::ensure!(
        std::env::args().skip(1).eq(["setup"]),
        "Usage: cargo xtask setup"
    );
    let sdk = xtask::setup()?;
    println!("wasm32-wasip2 ready. WASI SDK at {}", sdk.display());
    Ok(())
}
