use std::collections::HashSet;
use std::fs;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, SystemTime};

use inotify::{Inotify, WatchMask};

// how long the event poll waits before the fallback snapshot check and tick run
const POLL_MS: i32 = 200;

// deep enough for any real shell, shallow enough to stop a symlink loop
const MAX_DEPTH: usize = 32;

pub fn wait_for_change(folder: &Path, before: Option<SystemTime>, mut tick: impl FnMut()) {
    let mut inotify = watch_tree(folder);
    let mut buffer = [0u8; 4096];

    loop {
        tick();

        if snapshot(folder) != before {
            return;
        }

        let Some(watcher) = &mut inotify else {
            thread::sleep(Duration::from_millis(POLL_MS as u64));

            continue;
        };

        let mut descriptor = libc::pollfd {
            fd: watcher.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };

        let ready = unsafe { libc::poll(&mut descriptor, 1, POLL_MS) };

        if ready > 0
            && let Ok(mut events) = watcher.read_events(&mut buffer)
            && events.next().is_some()
        {
            return;
        }
    }
}

// watches the source tree; none falls back to the snapshot poll
fn watch_tree(folder: &Path) -> Option<Inotify> {
    let inotify = Inotify::init().ok()?;
    let mut visited = HashSet::new();

    if let Ok(canonical) = fs::canonicalize(folder) {
        visited.insert(canonical);
    }

    add_watches(&inotify, folder, 0, &mut visited)?;

    Some(inotify)
}

fn add_watches(
    inotify: &Inotify,
    folder: &Path,
    depth: usize,
    visited: &mut HashSet<PathBuf>,
) -> Option<()> {
    let mask = WatchMask::MODIFY
        | WatchMask::CREATE
        | WatchMask::DELETE
        | WatchMask::MOVED_FROM
        | WatchMask::MOVED_TO
        | WatchMask::ATTRIB
        | WatchMask::CLOSE_WRITE;

    inotify.watches().add(folder, mask).ok()?;

    if depth >= MAX_DEPTH {
        return Some(());
    }

    let Ok(entries) = fs::read_dir(folder) else {
        return Some(());
    };

    for entry in entries.flatten() {
        let path = entry.path();

        let Ok(metadata) = fs::metadata(&path) else {
            continue;
        };

        if !metadata.is_dir() {
            continue;
        }

        let Ok(canonical) = fs::canonicalize(&path) else {
            continue;
        };

        if !visited.insert(canonical) {
            continue;
        }

        let _ = add_watches(inotify, &path, depth + 1, visited);
    }

    Some(())
}

// the newest time in the folder, which moves forward whenever anything in it is saved
pub fn snapshot(folder: &Path) -> Option<SystemTime> {
    let mut visited = HashSet::new();

    if let Ok(canonical) = fs::canonicalize(folder) {
        visited.insert(canonical);
    }

    snapshot_folder(folder, 0, &mut visited)
}

fn snapshot_folder(
    folder: &Path,
    depth: usize,
    visited: &mut HashSet<PathBuf>,
) -> Option<SystemTime> {
    // folders count too, since adding or removing a file only changes its folder's time
    let mut latest = modified(folder);

    if depth >= MAX_DEPTH {
        return latest;
    }

    let Ok(entries) = fs::read_dir(folder) else {
        return latest;
    };

    for entry in entries.flatten() {
        let path = entry.path();

        let Ok(file_type) = entry.file_type() else {
            continue;
        };

        let follows_directory = if file_type.is_dir() {
            true
        } else if file_type.is_symlink() {
            fs::metadata(&path).is_ok_and(|metadata| metadata.is_dir())
        } else {
            false
        };

        let time = if follows_directory {
            let Ok(canonical) = fs::canonicalize(&path) else {
                continue;
            };

            // a symlink loop or a second path to the same folder stops here
            if !visited.insert(canonical) {
                latest = Option::max(latest, modified(&path));

                continue;
            }

            snapshot_folder(&path, depth + 1, visited)
        } else {
            modified(&path)
        };

        latest = Option::max(latest, time);
    }

    latest
}

fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("loki-{name}-{}", std::process::id()));

        let _ = fs::remove_dir_all(&folder);

        fs::create_dir_all(&folder).expect("failed to create test folder");

        folder
    }

    #[test]
    fn waits_for_a_file_edit() {
        let root = test_folder("watch-edit");
        let file = root.join("main.rs");

        fs::write(&file, "one").expect("failed to write file");

        let before = snapshot(&root);
        let path = file.clone();

        let writer = thread::spawn(move || {
            thread::sleep(Duration::from_millis(50));
            fs::write(path, "one two").expect("failed to edit file");
        });

        wait_for_change(&root, before, || {});

        writer.join().expect("writer failed");

        fs::remove_dir_all(&root).expect("failed to clean test folder");
    }

    #[test]
    fn snapshot_survives_symlink_cycles() {
        use std::os::unix::fs::symlink;

        let root = test_folder("watch-cycle");
        let nested = root.join("nested");

        fs::create_dir_all(&nested).expect("failed to create nested folder");
        fs::write(nested.join("file.rs"), "test").expect("failed to write test file");
        symlink(&root, nested.join("loop")).expect("failed to create symlink");

        assert!(snapshot(&root).is_some());

        fs::remove_dir_all(&root).expect("failed to clean test folder");
    }
}
