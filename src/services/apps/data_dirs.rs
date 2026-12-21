use std::env;
use std::path::PathBuf;

// the user's own dir comes first, so their files win over the system's
pub fn find() -> Vec<PathBuf> {
    let mut dirs = Vec::new();

    if let Some(home) = data_home() {
        dirs.push(home);
    }

    let system = env::var("XDG_DATA_DIRS").unwrap_or_default();

    // an unset or empty XDG_DATA_DIRS means these two, as the spec says
    let system = if system.is_empty() {
        String::from("/usr/local/share:/usr/share")
    } else {
        system
    };

    for dir in system.split(':') {
        let path = PathBuf::from(dir);

        if path.is_absolute() {
            dirs.push(path);
        }
    }

    dirs
}

fn data_home() -> Option<PathBuf> {
    if let Ok(dir) = env::var("XDG_DATA_HOME") {
        let path = PathBuf::from(dir);

        if path.is_absolute() {
            return Some(path);
        }
    }

    let home = env::var("HOME").ok()?;

    Some(PathBuf::from(home).join(".local/share"))
}
