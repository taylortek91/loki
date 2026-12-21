use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, PoisonError};

// the theme picked by set_theme, none until then
static THEME: Mutex<Option<String>> = Mutex::new(None);

// an icon name and the size it was asked at
type Asked = (String, u32);

// every icon asked for, so a lookup is a directory walk only once
static FOUND: LazyLock<Mutex<HashMap<Asked, Option<PathBuf>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

// the theme the desktop uses, read from gtk's settings when nothing was picked
const FALLBACK_THEME: &str = "hicolor";

// a theme every icon set inherits from, so it is always searched last
const BASE_THEME: &str = "hicolor";

/*
 * the icon themes a shell draws from, the same ones gtk apps use:
 * an icon name like "folder-open" becomes a file under
 * <data dir>/icons/<theme>/<size>/<context>/folder-open.svg
 */
/// looks icon names up in the desktop's icon themes, see its methods.
pub struct Icons;

impl Icons {
    /// uses this theme instead of the desktop's, for every icon after it
    pub fn set_theme(theme: &str) {
        let mut current = THEME.lock().unwrap_or_else(PoisonError::into_inner);

        *current = Some(String::from(theme));

        FOUND.lock().unwrap_or_else(PoisonError::into_inner).clear();
    }

    /// the theme in use: the one set, else gtk's, else hicolor
    pub fn theme() -> String {
        if let Some(theme) = THEME.lock().unwrap_or_else(PoisonError::into_inner).clone() {
            return theme;
        }

        gtk_icon_theme().unwrap_or_else(|| String::from(FALLBACK_THEME))
    }

    /*
     * the file for an icon at about this size, large enough to be scaled
     * down rather than up. a name that is already a path to a file is
     * handed back as it is, so an app can mix themed and plain icons.
     */
    /// the file for an icon at about this size, none when no theme has it.
    pub fn path(name: &str, size: u32) -> Option<PathBuf> {
        if name.is_empty() {
            return None;
        }

        let named = Path::new(name);

        if named.is_absolute() {
            return named.is_file().then(|| named.to_path_buf());
        }

        // a theme icon is a single file name, never a path that could climb out of the theme
        if name.contains('/') || name.contains('\\') || name == "." || name == ".." {
            return None;
        }

        let key = (String::from(name), size);

        if let Some(found) = FOUND
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
        {
            return found.clone();
        }

        let found = search(name, size, &roots(), &theme_chain());

        FOUND
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key, found.clone());

        found
    }
}

impl Default for Icons {
    fn default() -> Self {
        Self
    }
}

// every place themes are installed, most specific first
fn roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();

    let mut push = |path: PathBuf| {
        if !roots.contains(&path) {
            roots.push(path);
        }
    };

    push(data_home().join("icons"));

    // the old place themes were put before XDG, still read by most apps
    push(home().join(".icons"));

    for dir in data_dirs() {
        push(dir.join("icons"));
    }

    roots
}

// where flat pixmaps live, the last resort of the icon spec
fn pixmap_roots() -> Vec<PathBuf> {
    let mut roots = vec![data_home().join("pixmaps")];

    for dir in data_dirs() {
        roots.push(dir.join("pixmaps"));
    }

    roots
}

fn home() -> PathBuf {
    env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

fn data_home() -> PathBuf {
    env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home().join(".local/share"))
}

fn data_dirs() -> Vec<PathBuf> {
    match env::var_os("XDG_DATA_DIRS") {
        Some(dirs) if !dirs.is_empty() => env::split_paths(&dirs)
            .filter(|path| path.is_absolute())
            .collect(),
        _ => vec![
            PathBuf::from("/usr/local/share"),
            PathBuf::from("/usr/share"),
        ],
    }
}

// gtk keeps the icon theme in its settings file, which is all the desktop writes
fn gtk_icon_theme() -> Option<String> {
    let config = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home().join(".config"));

    // gtk4 first, then gtk3, then the shared one
    for file in [
        "gtk-4.0/settings.ini",
        "gtk-3.0/settings.ini",
        "gtk-4.0/gtk.css",
    ] {
        let path = config.join(file);

        let Ok(contents) = fs::read_to_string(path) else {
            continue;
        };

        for line in contents.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };

            if key.trim() != "gtk-icon-theme-name" {
                continue;
            }

            // settings.ini keeps it plain, a css file quotes it
            let value = value.trim().trim_matches(['"', '\'']);

            if !value.is_empty() {
                return Some(String::from(value));
            }
        }
    }

    None
}

fn valid_theme_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains('/')
        && !name.contains('\\')
        && !name.chars().any(char::is_control)
}

// the theme asked for, then the ones it inherits from, then hicolor
fn theme_chain() -> Vec<String> {
    let theme = Icons::theme();

    let mut chain = if valid_theme_name(&theme) {
        vec![theme]
    } else {
        Vec::new()
    };

    let mut index = 0;

    // inherits can name a theme that inherits back, the seen list stops that
    while index < chain.len() {
        let theme = chain[index].clone();
        index += 1;

        for parent in inherits(&theme) {
            if valid_theme_name(&parent) && !chain.contains(&parent) {
                chain.push(parent);
            }
        }
    }

    if !chain.iter().any(|theme| theme == BASE_THEME) {
        chain.push(String::from(BASE_THEME));
    }

    chain
}

fn inherits(theme: &str) -> Vec<String> {
    for root in roots() {
        let index = root.join(theme).join("index.theme");

        let Ok(contents) = fs::read_to_string(index) else {
            continue;
        };

        for line in contents.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };

            if key.trim() != "Inherits" {
                continue;
            }

            return value
                .split(',')
                .map(str::trim)
                .filter(|parent| !parent.is_empty())
                .map(String::from)
                .collect();
        }
    }

    Vec::new()
}

fn safe_relative_path(path: &str) -> bool {
    let path = Path::new(path);

    !path.is_absolute()
        && !path.as_os_str().is_empty()
        && path
            .components()
            .all(|part| matches!(part, std::path::Component::Normal(_)))
}

// one directory a theme keeps icons in
struct Directory {
    path: String,
    size: u32,

    // scalable icons grow, so any size fits between min and max
    min: u32,
    max: u32,
    scalable: bool,
}

impl Directory {
    // how far this directory is from the size asked for, smaller is better
    fn distance(&self, size: u32) -> u32 {
        if self.scalable {
            if size < self.min {
                return self.min - size;
            }

            if size > self.max {
                return size - self.max;
            }

            return 0;
        }

        self.size.abs_diff(size)
    }
}

// one section of an index.theme: its keys and what they are set to
type Section = HashMap<String, String>;

fn directories(theme_root: &Path) -> Vec<Directory> {
    let Ok(contents) = fs::read_to_string(theme_root.join("index.theme")) else {
        return Vec::new();
    };

    // every section's keys, so the order of the lines does not matter
    let mut sections: HashMap<String, Section> = HashMap::new();
    let mut section = String::new();

    for line in contents.lines() {
        let line = line.trim();

        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        if line.starts_with('[') && line.ends_with(']') {
            section = String::from(&line[1..line.len() - 1]);

            continue;
        }

        let Some((key, value)) = line.split_once('=') else {
            continue;
        };

        sections
            .entry(section.clone())
            .or_default()
            .insert(String::from(key.trim()), String::from(value.trim()));
    }

    let mut listed: Vec<String> = Vec::new();

    if let Some(theme) = sections.get("Icon Theme") {
        for key in ["Directories", "ScaledDirectories"] {
            let Some(value) = theme.get(key) else {
                continue;
            };

            listed.extend(
                value
                    .split(',')
                    .filter(|dir| !dir.is_empty() && safe_relative_path(dir))
                    .map(String::from),
            );
        }
    }

    listed
        .into_iter()
        .filter_map(|path| {
            let section = sections.get(&path)?;

            let size: u32 = section.get("Size")?.parse().ok()?;

            let scalable = section.get("Type").is_some_and(|kind| kind == "Scalable");

            let min = section
                .get("MinSize")
                .and_then(|value| value.parse().ok())
                .unwrap_or(size);

            let max = section
                .get("MaxSize")
                .and_then(|value| value.parse().ok())
                .unwrap_or(size);

            Some(Directory {
                path,
                size,
                min,
                max,
                scalable,
            })
        })
        .collect()
}

// the extensions an icon may be stored as, vector first since it scales cleanly
const EXTENSIONS: [&str; 2] = ["svg", "png"];

fn search(name: &str, size: u32, roots: &[PathBuf], chain: &[String]) -> Option<PathBuf> {
    // a name that already says what it is keeps that, else the extensions are tried
    let (stem, wanted): (&str, Vec<&str>) = match name.rsplit_once('.') {
        Some((stem, extension))
            if EXTENSIONS
                .iter()
                .any(|known| known.eq_ignore_ascii_case(extension)) =>
        {
            (stem, vec![extension])
        }

        _ => (name, EXTENSIONS.to_vec()),
    };

    for theme in chain {
        for root in roots {
            let theme_root = root.join(theme);

            let mut directories = directories(&theme_root);

            if directories.is_empty() {
                continue;
            }

            directories.sort_by_key(|dir| (dir.distance(size), u32::MAX - dir.size));

            for directory in directories {
                for extension in &wanted {
                    let path = theme_root
                        .join(&directory.path)
                        .join(format!("{stem}.{extension}"));

                    if path.is_file() {
                        return Some(path);
                    }
                }
            }
        }
    }

    // flat pixmaps have no theme or size to choose between
    for root in pixmap_roots() {
        for extension in &wanted {
            let path = root.join(format!("{stem}.{extension}"));

            if path.is_file() {
                return Some(path);
            }
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    // a theme tree in a directory of its own, removed when the test is done
    struct Tree {
        root: PathBuf,
    }

    impl Tree {
        fn new(name: &str) -> Self {
            let root = env::temp_dir().join(format!("loki-icons-{name}-{}", std::process::id()));

            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(&root).unwrap();

            Self { root }
        }

        fn file(&self, path: &str) {
            let path = self.root.join(path);

            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"icon").unwrap();
        }

        fn theme(&self, theme: &str, directories: &[(&str, u32, bool)], inherits: Option<&str>) {
            let mut index = String::from("[Icon Theme]\n");

            let listed: Vec<&str> = directories.iter().map(|(path, _, _)| *path).collect();

            index.push_str(&format!("Directories={}\n", listed.join(",")));

            if let Some(inherits) = inherits {
                index.push_str(&format!("Inherits={inherits}\n"));
            }

            for (path, size, scalable) in directories {
                index.push_str(&format!(
                    "\n[{path}]\nSize={size}\nType={}\n",
                    if *scalable { "Scalable" } else { "Fixed" }
                ));

                if *scalable {
                    index.push_str("MinSize=1\nMaxSize=512\n");
                }
            }

            let path = self.root.join(theme).join("index.theme");
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, index).unwrap();
        }
    }

    impl Drop for Tree {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn finds_the_closest_size_and_prefers_scalable() {
        let tree = Tree::new("sizes");

        tree.theme(
            "test",
            &[
                ("16x16/apps", 16, false),
                ("128x128/apps", 128, false),
                ("scalable/apps", 64, true),
            ],
            None,
        );

        tree.file("test/16x16/apps/folder.svg");
        tree.file("test/128x128/apps/folder.svg");
        tree.file("test/scalable/apps/folder.svg");

        let chain = vec![String::from("test")];

        let found = search("folder", 24, std::slice::from_ref(&tree.root), &chain).unwrap();

        // the scalable one is exactly 24, the fixed ones are 8 and 104 away
        assert_eq!(found, tree.root.join("test/scalable/apps/folder.svg"));
    }

    #[test]
    fn a_larger_fixed_icon_beats_a_smaller_one() {
        let tree = Tree::new("larger");

        tree.theme(
            "test",
            &[("16x16/apps", 16, false), ("48x48/apps", 48, false)],
            None,
        );

        tree.file("test/16x16/apps/edit.png");
        tree.file("test/48x48/apps/edit.png");

        let chain = vec![String::from("test")];

        let found = search("edit", 32, std::slice::from_ref(&tree.root), &chain).unwrap();

        assert_eq!(found, tree.root.join("test/48x48/apps/edit.png"));
    }

    #[test]
    fn follows_inherits_then_hicolor() {
        let tree = Tree::new("inherits");

        tree.theme("mine", &[("32x32/apps", 32, false)], Some("parent,hicolor"));
        tree.theme("parent", &[("32x32/apps", 32, false)], None);

        tree.file("parent/32x32/apps/star.svg");

        let chain = vec![
            String::from("mine"),
            String::from("parent"),
            String::from("hicolor"),
        ];

        assert_eq!(
            search("star", 32, std::slice::from_ref(&tree.root), &chain).unwrap(),
            tree.root.join("parent/32x32/apps/star.svg"),
        );

        // a name with an extension only tries that one
        tree.file("parent/32x32/apps/dot.png");

        assert!(search("dot.svg", 32, std::slice::from_ref(&tree.root), &chain).is_none());
        assert_eq!(
            search("dot.png", 32, std::slice::from_ref(&tree.root), &chain).unwrap(),
            tree.root.join("parent/32x32/apps/dot.png"),
        );
    }
}
