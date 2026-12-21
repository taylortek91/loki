use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

include!(concat!(env!("OUT_DIR"), "/library.rs"));

/*
 * only files whose contents changed are rewritten,
 * because a newer timestamp makes cargo rebuild loki from scratch
 */
pub fn unpack(folder: &Path) {
    for (name, contents) in FILES {
        let path = folder.join(name);

        if fs::read(&path).is_ok_and(|current| current == *contents) {
            continue;
        }

        let parent = path.parent().expect("failed to find library folder");

        fs::create_dir_all(parent).expect("failed to create library folder");

        fs::write(&path, contents).expect("failed to unpack library");
    }

    let keep: HashSet<PathBuf> = FILES.iter().map(|(name, _)| PathBuf::from(name)).collect();

    remove_stale(folder, &keep);
}

// removes files left by an older version, staying inside the library folder
fn remove_stale(folder: &Path, keep: &HashSet<PathBuf>) {
    let mut directories = Vec::new();

    remove_stale_in(folder, folder, keep, &mut directories);

    // post-order, so children are removed before their parent
    for directory in directories {
        // only succeeds when the folder is empty
        let _ = fs::remove_dir(directory);
    }
}

fn remove_stale_in(
    root: &Path,
    folder: &Path,
    keep: &HashSet<PathBuf>,
    directories: &mut Vec<PathBuf>,
) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();

        let Ok(file_type) = entry.file_type() else {
            continue;
        };

        if file_type.is_dir() {
            remove_stale_in(root, &path, keep, directories);

            directories.push(path);
        } else {
            let Ok(relative) = path.strip_prefix(root) else {
                continue;
            };

            if !keep.contains(relative) {
                let _ = fs::remove_file(&path);
            }
        }
    }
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
    fn stale_files_are_removed_only_inside_library() {
        let root = test_folder("stale-library");
        let outside = test_folder("stale-outside");

        let keep = root.join("src").join("keep.rs");
        let stale = root.join("src").join("old").join("removed.rs");
        let outside_file = outside.join("keep.rs");

        for path in [&keep, &stale, &outside_file] {
            fs::create_dir_all(path.parent().expect("file has no parent"))
                .expect("failed to create parent");
            fs::write(path, "test").expect("failed to write test file");
        }

        let keep: HashSet<PathBuf> = [PathBuf::from("src/keep.rs")].into_iter().collect();

        remove_stale(&root, &keep);

        assert!(root.join("src").join("keep.rs").exists());
        assert!(!root.join("src").join("old").join("removed.rs").exists());
        assert!(!root.join("src").join("old").exists());
        assert!(outside_file.exists());

        fs::remove_dir_all(&root).expect("failed to clean test folder");
        fs::remove_dir_all(&outside).expect("failed to clean test folder");
    }
}
