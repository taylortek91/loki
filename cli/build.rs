use std::env;
use std::fs;
use std::path::{Path, PathBuf};

// besides src, the library needs its manifest and the lock file it was tested with
const EXTRA_FILES: [&str; 2] = ["Cargo.toml", "Cargo.lock"];

fn main() {
    let cli = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("failed to find cli folder"));

    let library = cli.parent().expect("failed to find library folder");

    let mut files = Vec::new();

    collect(library, &library.join("src"), &mut files);

    files.extend(EXTRA_FILES.map(String::from));

    files.sort();

    let output = PathBuf::from(env::var("OUT_DIR").expect("failed to find build output folder"));

    // the library is only ever a dependency, so workspace members and examples do not belong
    let manifest_path = library.join("Cargo.toml");
    let manifest = fs::read_to_string(&manifest_path).expect("failed to read library manifest");
    let stripped_manifest = output.join("library-Cargo.toml");

    fs::write(&stripped_manifest, strip_manifest(&manifest))
        .expect("failed to write stripped library manifest");

    let entries: String = files
        .iter()
        .map(|file| {
            let path = if file == "Cargo.toml" {
                &stripped_manifest
            } else {
                &library.join(file)
            };

            entry(file, path)
        })
        .collect();

    let source = format!("pub static FILES: &[(&str, &[u8])] = &[\n{entries}];\n");

    fs::write(output.join("library.rs"), source).expect("failed to write library list");

    // cargo looks inside the src folder too, so any edit to the library repacks it
    for watched in ["src", "Cargo.toml", "Cargo.lock"] {
        let path = library.join(watched);

        println!("cargo:rerun-if-changed={}", path.display());
    }
}

// include_bytes copies the file into the loki binary when it is compiled
fn entry(file: &str, path: &Path) -> String {
    format!("    ({file:?}, include_bytes!({path:?})),\n")
}

// removes [workspace] and [[example]] sections from the embedded manifest
fn strip_manifest(manifest: &str) -> String {
    let mut stripped = String::new();
    let mut skip = false;

    for line in manifest.lines() {
        let trimmed = line.trim();

        if trimmed.starts_with('[') {
            skip = trimmed == "[workspace]" || trimmed.starts_with("[[example]]");
        }

        if !skip {
            stripped.push_str(line);
            stripped.push('\n');
        }
    }

    stripped
}

// records every file under the folder as a path relative to the library root
fn collect(library: &Path, folder: &Path, files: &mut Vec<String>) {
    let mut entries: Vec<PathBuf> = fs::read_dir(folder)
        .expect("failed to read library folder")
        .map(|entry| entry.expect("failed to read library entry").path())
        .collect();

    entries.sort();

    for path in entries {
        if path.is_dir() {
            collect(library, &path, files);

            continue;
        }

        let relative = path
            .strip_prefix(library)
            .expect("failed to make library path relative");

        files.push(relative.display().to_string());
    }
}
