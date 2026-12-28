mod components;
mod snapshots;

use anyhow::{Result, ensure};
use expect_test::Expect;
use std::{
    ffi::OsString,
    fs,
    path::{Component, Path, PathBuf},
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
            root: tempfile::tempdir()?,
            components: components::build(&self.flora)?,
        };
        for (path, text) in self.files {
            workspace.write(path, text)?;
        }
        Ok(workspace)
    }

    pub fn run(self, args: impl IntoIterator<Item = impl Into<OsString>>) -> Result<Output> {
        self.build()?.run(args)
    }
}

pub struct Workspace {
    root: TempDir,
    components: Vec<PathBuf>,
}

impl Workspace {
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
        let mut args: Vec<_> = args.into_iter().map(Into::into).collect();
        args.extend(self.components.iter().map(|p| p.as_os_str().to_owned()));
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let status = bloom::Invocation {
            cwd: self.root.path().to_owned(),
            args,
        }
        .run(&mut stdout, &mut stderr)?;
        Ok(Output {
            status,
            stdout: String::from_utf8(stdout)?,
            stderr: String::from_utf8(stderr)?,
        })
    }
}

#[derive(Debug)]
pub struct Output {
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
    pub fn json(&self) -> Result<serde_json::Value> {
        Ok(serde_json::from_str(&self.stdout)?)
    }
}
