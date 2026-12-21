use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

// every file under the dir, in sorted order so the same file wins every scan
pub fn files(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut visited = HashSet::new();

    add(dir, &mut found, &mut visited);

    found.sort();

    found
}

fn add(dir: &Path, found: &mut Vec<PathBuf>, visited: &mut HashSet<PathBuf>) {
    // a symlink cycle inside an applications dir must not recurse forever
    let canonical = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());

    if !visited.insert(canonical) {
        return;
    }

    // a missing dir just has no files
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();

        // follows links, which is how nix puts files into the profile dirs
        if path.is_dir() {
            add(&path, found, visited);
        } else {
            found.push(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn a_directory_loop_does_not_recurse_forever() {
        let root = std::env::temp_dir().join(format!("loki-walk-test-{}", std::process::id()));

        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("apps")).expect("failed to make test dir");
        fs::write(root.join("apps/one.desktop"), "one").expect("failed to write file");
        symlink(root.join("apps"), root.join("apps/loop")).expect("failed to make symlink");

        let found = files(&root.join("apps"));

        fs::remove_dir_all(&root).ok();

        assert!(found.iter().any(|path| path.ends_with("one.desktop")));
    }
}
