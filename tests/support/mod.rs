mod snapshots;

use anyhow::{Result, ensure};
use expect_test::Expect;
use std::{
    ffi::OsString,
    fs,
    path::{Component, Path},
    process::ExitCode,
};
use tempfile::TempDir;

#[derive(Default)]
pub struct BloomFixture<'a> {
    files: Vec<(&'a str, &'a str)>,
    flora: Vec<&'a str>,
}

impl<'a> BloomFixture<'a> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn file(mut self, path: &'a str, contents: &'a str) -> Self {
        self.files.push((path, contents));
        self
    }

    pub fn flora(mut self, names: impl IntoIterator<Item = &'a str>) -> Self {
        self.flora.extend(names);
        self
    }

    pub fn build(self) -> Result<Workspace> {
        let workspace = Workspace {
            // Keep local flora paths inside the checkout's Cargo workspace.
            root: tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR"))?,
        };
        for (path, text) in self.files {
            workspace.write(path, text)?;
        }
        if !self.flora.is_empty() && !workspace.root.path().join("Bloom.toml").exists() {
            let mut manifest = String::from("[flora]\n");
            for name in self.flora.into_iter().filter(|name| *name != "core") {
                manifest.push_str(&format!("{name} = {{ path = \"../flora/{name}\" }}\n"));
            }
            workspace.write("Bloom.toml", &manifest)?;
        }
        Ok(workspace)
    }

    pub fn run(self, args: impl IntoIterator<Item = impl Into<OsString>>) -> Result<Output> {
        self.build()?.run(args)
    }
}

pub struct Workspace {
    root: TempDir,
}

impl Workspace {
    pub fn read(&self, path: &str) -> Result<String> {
        Ok(fs::read_to_string(self.root.path().join(path))?)
    }

    pub fn write(&self, path: &str, text: &str) -> Result<()> {
        ensure!(
            Path::new(path)
                .components()
                .all(|c| matches!(c, Component::Normal(_) | Component::CurDir)),
            "fixture path must stay in the workspace"
        );
        let file = self.root.path().join(path);
        fs::create_dir_all(file.parent().unwrap())?;
        fs::write(file, unindent::unindent(text))?;
        Ok(())
    }

    pub fn run(&self, args: impl IntoIterator<Item = impl Into<OsString>>) -> Result<Output> {
        let args: Vec<OsString> = args.into_iter().map(Into::into).collect();
        let inspect = args.first().is_some_and(|s| s == "inspect");
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let status = bloom::Invocation {
            cwd: self.root.path().to_owned(),
            args,
        }
        .run(&mut stdout, &mut stderr)?;
        Ok(Output {
            inspect,
            status,
            stdout: String::from_utf8(stdout)?,
            stderr: String::from_utf8(stderr)?,
        })
    }
}

#[derive(Debug)]
pub struct Output {
    inspect: bool,
    status: ExitCode,
    stdout: String,
    stderr: String,
}

impl Output {
    pub fn expect_success(&self) -> &Self {
        assert_eq!(self.status, ExitCode::SUCCESS, "{self:#?}");
        self
    }
    pub fn expect_failure(&self) -> &Self {
        assert_eq!(self.status, ExitCode::FAILURE, "{self:#?}");
        self
    }
    pub fn expect_stdout(&self, expected: Expect) -> &Self {
        expected.assert_eq(&self.stdout);
        self
    }
    pub fn expect_stderr(&self, expected: Expect) -> &Self {
        expected.assert_eq(&self.stderr);
        self
    }
    pub fn workspace(&self) -> Result<bloom_cli_sdk::Inspection> {
        Ok(serde_json::from_str(&self.stdout)?)
    }
    pub fn parse(&self) -> Result<bloom_cli_sdk::Parse> {
        Ok(serde_json::from_str(&self.stdout)?)
    }
}
