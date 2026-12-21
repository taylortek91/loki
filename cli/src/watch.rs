use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, SystemTime};

// a rebuild takes seconds, so checking twice a second is quick enough
const INTERVAL: Duration = Duration::from_millis(500);

// deep enough for any real shell, shallow enough to stop a symlink loop
const MAX_DEPTH: usize = 32;

pub fn wait_for_change(folder: &Path, before: Option<SystemTime>, mut tick: impl FnMut()) {
    loop {
        tick();

        if snapshot(folder) != before {
            return;
        }

        thread::sleep(INTERVAL);
    }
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
