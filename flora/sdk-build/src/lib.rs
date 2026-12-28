//! Evaluate trusted grammar.js files on the build host, never in bloom serve.
use std::{env, fs, path::PathBuf};
pub fn grammar(path: &str, output: &str) -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed={path}");
    let json = tree_sitter_generate::load_grammar_file(path.as_ref(), Some("native"))?;
    fs::write(PathBuf::from(env::var("OUT_DIR")?).join(output), json)?;
    Ok(())
}
