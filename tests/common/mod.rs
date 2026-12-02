//! Shared test helper: a temporary fake home and a way to run `palette` in it.
#![allow(dead_code)] // each test file uses a different subset

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tempfile::TempDir;

pub struct Home {
    pub dir: TempDir,
}

impl Home {
    pub fn new() -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
        }
    }

    pub fn palette_dir(&self) -> PathBuf {
        self.dir.path().join(".config/palette")
    }

    /// Runs as on a Mac whatever system the tests run on (`PALETTE_PLATFORM`
    /// works in fake homes): these tests were written for the Mac's targets.
    /// `tests/linux.rs` asks for Linux with `run_env`.
    pub fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_palette"))
            .args(args)
            .env("PALETTE_HOME", self.dir.path())
            .env("PALETTE_PLATFORM", "macos")
            .env_remove("XDG_CONFIG_HOME")
            .output()
            .unwrap()
    }

    /// `run` with extra environment variables (`PALETTE_PLATFORM`, …).
    pub fn run_env(&self, args: &[&str], env: &[(&str, &str)]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_palette"));
        command
            .args(args)
            .env("PALETTE_HOME", self.dir.path())
            .env("PALETTE_PLATFORM", "macos")
            .env_remove("XDG_CONFIG_HOME");
        for (k, v) in env {
            command.env(k, v);
        }
        command.output().unwrap()
    }

    /// `run_env`, assert success, return stdout.
    pub fn ok_env(&self, args: &[&str], env: &[(&str, &str)]) -> String {
        let out = self.run_env(args, env);
        assert!(
            out.status.success(),
            "{args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    }

    /// Run, assert success, return stdout.
    pub fn ok(&self, args: &[&str]) -> String {
        let out = self.run(args);
        assert!(
            out.status.success(),
            "{args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    }

    /// Run, assert failure, return stderr.
    pub fn fails(&self, args: &[&str]) -> String {
        let out = self.run(args);
        assert!(!out.status.success(), "{args:?} unexpectedly succeeded");
        String::from_utf8(out.stderr).unwrap()
    }

    pub fn add_theme(&self, name: &str, colors: &str) -> PathBuf {
        let dir = self.palette_dir().join("themes").join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("colors.toml"), colors).unwrap();
        dir
    }

    pub fn current_file(&self, name: &str) -> String {
        fs::read_to_string(self.palette_dir().join("current").join(name)).unwrap()
    }
}

pub fn bundled(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("themes")
        .join(name)
        .join("colors.toml");
    fs::read_to_string(path).unwrap()
}

impl Home {
    pub fn path(&self, rel: &str) -> PathBuf {
        self.dir.path().join(rel)
    }

    pub fn write(&self, rel: &str, text: &str) -> PathBuf {
        let path = self.path(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        path
    }

    pub fn read(&self, rel: &str) -> String {
        fs::read_to_string(self.path(rel)).unwrap()
    }
}

/// A home with a SketchyBar config, a theme set and the bar managed by Palette.
pub fn bar_home() -> Home {
    let home = Home::new();
    home.write(
        ".config/sketchybar/sketchybarrc",
        include_str!("../fixtures/sketchybarrc-owner"),
    );
    home.ok(&["set", "tokyo-night"]);
    home.ok(&["desktop", "bar", "apply"]);
    home
}
