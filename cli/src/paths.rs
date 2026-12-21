use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{self, Path, PathBuf};

// where the user writes their shell
pub fn config() -> PathBuf {
    if let Some(folder) = config_override() {
        return folder;
    }

    // set by `loki target`, for a shell kept outside ~/.config
    if let Ok(saved) = fs::read_to_string(target_file())
        && let Some(folder) = saved_target(&saved)
    {
        return folder;
    }

    default_config()
}

fn saved_target(saved: &str) -> Option<PathBuf> {
    let saved = saved.trim_end_matches(['\n', '\r']);

    if saved.is_empty() {
        return None;
    }

    Some(PathBuf::from(saved))
}

// lets the maintainer build another shell folder without changing the saved target
pub fn config_override() -> Option<PathBuf> {
    let folder = PathBuf::from(env::var_os("LOKI_CONFIG")?);

    if folder.as_os_str().is_empty() {
        return None;
    }

    if folder.is_absolute() {
        Some(folder)
    } else {
        path::absolute(folder).ok()
    }
}

pub fn default_config() -> PathBuf {
    base("XDG_CONFIG_HOME", ".config").join("loki")
}

// where `loki target` saves the folder it was pointed at, kept per machine
pub fn target_file() -> PathBuf {
    base("XDG_STATE_HOME", ".local/state")
        .join("loki")
        .join("config-path")
}

// where loki keeps the library, the generated project and build output
pub fn cache() -> PathBuf {
    base("XDG_CACHE_HOME", ".cache").join("loki")
}

// the shell `loki compile` made, kept outside target so a clean doesn't remove it
pub fn shell() -> PathBuf {
    cache().join("loki-shell")
}

// the xdg variable wins when set to an absolute path, otherwise the usual folder inside home
fn base(variable: &str, fallback: &str) -> PathBuf {
    base_from(env::var_os(variable), fallback, &home())
}

fn base_from(value: Option<OsString>, fallback: &str, home: &Path) -> PathBuf {
    if let Some(folder) = value {
        let folder = PathBuf::from(folder);

        if folder.is_absolute() {
            return folder;
        }
    }

    home.join(fallback)
}

pub fn home() -> PathBuf {
    let home = env::var_os("HOME").expect("failed to find home: HOME is not set");

    PathBuf::from(home)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xdg_base_uses_only_absolute_values() {
        let home = Path::new("/home/test");

        assert_eq!(
            base_from(Some(OsString::from("/tmp/config")), ".config", home),
            PathBuf::from("/tmp/config")
        );

        assert_eq!(
            base_from(Some(OsString::from("")), ".config", home),
            home.join(".config")
        );

        assert_eq!(
            base_from(Some(OsString::from("relative")), ".config", home),
            home.join(".config")
        );

        assert_eq!(base_from(None, ".config", home), home.join(".config"));
    }

    #[test]
    fn saved_target_trims_only_newlines() {
        assert_eq!(
            saved_target(" /tmp/my shell \n"),
            Some(PathBuf::from(" /tmp/my shell "))
        );

        assert_eq!(
            saved_target("/tmp/shell\r\n"),
            Some(PathBuf::from("/tmp/shell"))
        );

        assert_eq!(saved_target("\n"), None);
    }
}
