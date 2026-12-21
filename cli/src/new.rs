use std::fs;
use std::io::{self, Write};
use std::path::{self, Path, PathBuf};
use std::process::ExitCode;

use crate::{paths, project, target};

const TEMPLATE: &[(&str, &str)] = &[("main.rs", include_str!("../template/main.rs"))];

// a full bar split over several files, for `loki new --example`
const EXAMPLE: &[(&str, &str)] = &[
    ("main.rs", include_str!("../template/example/src/main.rs")),
    ("bar.rs", include_str!("../template/example/src/bar.rs")),
    (
        "bar/left.rs",
        include_str!("../template/example/src/bar/left.rs"),
    ),
];

pub fn run(folder: Option<&str>, example: bool) -> ExitCode {
    let files = if example { EXAMPLE } else { TEMPLATE };

    // a folder on the command line skips the question, so scripts never wait for input
    let shell = match folder {
        Some(folder) => {
            let folder = expand_tilde(folder);

            path::absolute(folder).expect("failed to resolve folder")
        }
        None => paths::config_override().unwrap_or_else(ask),
    };

    let source = shell.join("src");

    // the user's own shell is never overwritten, so every file is checked before any is written
    let existing = files
        .iter()
        .map(|(name, _)| source.join(name))
        .chain(std::iter::once(shell.join("Cargo.toml")));

    for path in existing {
        if path.exists() {
            eprintln!("failed to create shell: {} already exists", path.display());

            return ExitCode::FAILURE;
        }
    }

    for (name, contents) in files {
        let path = source.join(name);

        let parent = path.parent().expect("failed to find shell folder");

        fs::create_dir_all(parent).expect("failed to create shell folder");

        fs::write(&path, contents).expect("failed to write shell file");

        println!("created {}", path.display());
    }

    // writes the editor's Cargo.toml before the first build
    project::prepare(&shell);

    // after writing, so a failed new never moves loki away from a working shell
    remember(&shell);

    ExitCode::SUCCESS
}

// points loki at the new shell, unless the override or saved target already does
fn remember(shell: &Path) {
    if paths::config_override().is_some() {
        return;
    }

    if shell == paths::config() {
        return;
    }

    // the default folder needs nothing saved
    if shell == paths::default_config() {
        target::clear();
    } else {
        target::save(shell);
    }
}

// enter, 1, or no input at all (end of input in a script) keep the default
fn ask() -> PathBuf {
    let default = paths::default_config();

    println!("where should the shell go?");
    println!("  1) {} (default)", default.display());
    println!("  2) somewhere else");

    if read_answer("> ") != "2" {
        return default;
    }

    let folder = read_answer("folder: ");

    // the terminal only expands ~ on the command line, not in an answer typed here
    let folder = expand_tilde(&folder);

    // an empty answer falls back to the default instead of the current folder
    if folder.as_os_str().is_empty() {
        return default;
    }

    path::absolute(folder).expect("failed to resolve folder")
}

fn expand_tilde(folder: &str) -> PathBuf {
    if folder == "~" {
        paths::home()
    } else if let Some(rest) = folder.strip_prefix("~/") {
        paths::home().join(rest)
    } else {
        PathBuf::from(folder)
    }
}

fn read_answer(prompt: &str) -> String {
    print!("{prompt}");

    io::stdout().flush().expect("failed to flush stdout");

    let mut answer = String::new();

    io::stdin()
        .read_line(&mut answer)
        .expect("failed to read answer");

    answer.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tilde_expansion_handles_bare_and_prefixed_paths() {
        let home = paths::home();

        assert_eq!(expand_tilde("~"), home);
        assert_eq!(expand_tilde("~/shell"), home.join("shell"));
        assert_eq!(expand_tilde("/tmp/shell"), PathBuf::from("/tmp/shell"));
        assert_eq!(expand_tilde("~other"), PathBuf::from("~other"));
    }
}
