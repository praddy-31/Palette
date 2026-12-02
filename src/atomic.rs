//! Writing files so that nobody ever reads half of one, and if Palette stops in the middle the
//! old file is still there. (Not synced to disk: a power cut can still lose the newest write.)

use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{Context, Result};

/// A name nothing else uses right now: the process id keeps other Palettes away, the counter
/// this one's own threads. A clock can't: macOS counts whole microseconds, so two threads can
/// read the same time.
pub fn unique_name() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    format!("palette-{}-{n}", std::process::id())
}

/// Replace `path`'s contents: a temporary file next to it, then a rename. Makes the folder,
/// keeps the file's permissions, and writes through a symlink (dotfiles managers), keeping it.
pub fn write(path: &Path, contents: impl AsRef<[u8]>) -> Result<()> {
    replace(path, contents.as_ref(), |mode| mode)
}

/// `write`, for a script: it ends up executable for whoever may read it.
pub fn write_script(path: &Path, contents: impl AsRef<[u8]>) -> Result<()> {
    replace(path, contents.as_ref(), |mode| {
        mode.map(|m| m | ((m & 0o444) >> 2)).or(Some(0o755))
    })
}

/// `write_script` or `write`, for a list of files of both kinds.
pub fn write_as(path: &Path, contents: impl AsRef<[u8]>, script: bool) -> Result<()> {
    match script {
        true => write_script(path, contents),
        false => write(path, contents),
    }
}

/// Put a backup back: the contents it had, with the permissions it had (`mode_of` it).
pub fn restore(path: &Path, contents: impl AsRef<[u8]>, mode: u32) -> Result<()> {
    replace(path, contents.as_ref(), |_| Some(mode))
}

pub fn mode_of(path: &Path) -> Result<u32> {
    let meta = fs::metadata(path).with_context(|| format!("reading {}", path.display()))?;
    Ok(meta.permissions().mode() & 0o7777)
}

/// `mode` turns the existing file's mode (`None`: a new file) into the one to set.
fn replace(path: &Path, contents: &[u8], mode: impl Fn(Option<u32>) -> Option<u32>) -> Result<()> {
    let existing = match fs::metadata(path) {
        Ok(m) => Some(m.permissions().mode() & 0o7777),
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
    };
    let real = match existing {
        Some(_) => {
            fs::canonicalize(path).with_context(|| format!("resolving {}", path.display()))?
        }
        None => path.to_path_buf(),
    };
    let dir = real.parent().context("no folder")?;
    fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    // Hidden and without the file's extension: apps watching the folder leave it alone.
    let temp = dir.join(format!(".{}.tmp", unique_name()));
    let written = create(&temp, existing.is_some())
        .and_then(|mut f| f.write_all(contents))
        .and_then(|()| match mode(existing) {
            Some(m) => fs::set_permissions(&temp, fs::Permissions::from_mode(m)),
            None => Ok(()),
        })
        .and_then(|()| fs::rename(&temp, &real));
    if written.is_err() {
        let _ = fs::remove_file(&temp);
    }
    written.with_context(|| format!("writing {}", path.display()))
}

/// `private`: nobody else may read it until it has the permissions of the file it replaces.
fn create(temp: &Path, private: bool) -> std::io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    if private {
        options.mode(0o600);
    }
    options.open(temp)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mode(path: &Path) -> u32 {
        fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn names_never_repeat_across_threads() {
        let threads: Vec<_> = (0..8)
            .map(|_| std::thread::spawn(|| (0..1000).map(|_| unique_name()).collect::<Vec<_>>()))
            .collect();
        let mut all: Vec<String> = threads
            .into_iter()
            .flat_map(|t| t.join().unwrap())
            .collect();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), 8000);
    }

    #[test]
    fn makes_folders_and_leaves_no_temporary_file() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("a/b/settings.toml");
        write(&file, "one").unwrap();
        write(&file, "two").unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "two");
        assert_eq!(names(file.parent().unwrap()), ["settings.toml"]);
    }

    #[test]
    fn keeps_permissions() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("starship.toml");
        fs::write(&file, "mine").unwrap();
        for m in [0o600, 0o644, 0o755] {
            fs::set_permissions(&file, fs::Permissions::from_mode(m)).unwrap();
            write(&file, "new").unwrap();
            assert_eq!(mode(&file), m);
        }
    }

    #[test]
    fn scripts_are_executable_by_those_who_can_read_them() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("sketchybarrc");
        write_script(&file, "#!/bin/bash\n").unwrap();
        assert_eq!(mode(&file), 0o755);
        for (before, after) in [(0o600, 0o700), (0o644, 0o755), (0o700, 0o700)] {
            fs::set_permissions(&file, fs::Permissions::from_mode(before)).unwrap();
            write_script(&file, "#!/bin/bash\n").unwrap();
            assert_eq!(mode(&file), after);
        }
    }

    #[test]
    fn a_replacement_is_never_readable_by_others_before_it_is_in_place() {
        let d = tempfile::tempdir().unwrap();
        let temp = d.path().join(".t");
        create(&temp, true).unwrap();
        assert_eq!(mode(&temp), 0o600);
        assert!(create(&temp, true).is_err(), "took over an existing file");
    }

    #[test]
    fn writes_through_a_symlink() {
        let d = tempfile::tempdir().unwrap();
        let real = d.path().join("dotfiles.toml");
        let link = d.path().join("config.toml");
        fs::write(&real, "old").unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        write(&link, "new").unwrap();
        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(fs::read_to_string(&real).unwrap(), "new");
    }

    #[test]
    fn a_failed_write_leaves_the_old_file_and_nothing_else() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("settings.toml");
        fs::write(&file, "old").unwrap();
        fs::set_permissions(d.path(), fs::Permissions::from_mode(0o555)).unwrap();
        assert!(write(&file, "new").is_err());
        fs::set_permissions(d.path(), fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "old");
        assert_eq!(names(d.path()), ["settings.toml"]);
    }

    #[test]
    fn a_reader_never_sees_half_a_file() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("settings.toml");
        let (a, b) = ("a".repeat(200_000), "b".repeat(200_000));
        write(&file, &a).unwrap();
        std::thread::scope(|s| {
            let writer = s.spawn(|| {
                for _ in 0..100 {
                    write(&file, &b).unwrap();
                    write(&file, &a).unwrap();
                }
            });
            while !writer.is_finished() {
                let seen = fs::read_to_string(&file).unwrap();
                assert!(seen == a || seen == b, "half a file: {} bytes", seen.len());
            }
        });
    }
}
