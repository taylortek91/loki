use std::env;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::Mutex;

use serde_json::Value;

use crate::Workspace;

// Enum indicating the configuration syntax supported by Hyprland (since 0.56 Lua support)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConfigProvider {
    Hyprlang, // hyprland.conf files
    Lua,      // hyprland.lua files
}

static HYPRLAND_CONFIG_PROVIDER: Mutex<Option<ConfigProvider>> = Mutex::new(None);

// hyprland keeps its sockets in a folder named after the running instance
fn socket(name: &str) -> Option<PathBuf> {
    let runtime = env::var_os("XDG_RUNTIME_DIR")?;
    let instance = env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?;

    let path = PathBuf::from(runtime)
        .join("hypr")
        .join(instance)
        .join(name);

    Some(path)
}

// one request per connection: hyprland answers, then closes it
fn request(command: &str) -> Option<String> {
    let path = socket(".socket.sock")?;

    let mut stream = UnixStream::connect(path).ok()?;

    stream.write_all(command.as_bytes()).ok()?;

    let mut reply = String::new();

    stream.read_to_string(&mut reply).ok()?;

    Some(reply)
}

// dispatch one focus request in the given syntax, true when hyprland accepts it
fn dispatch(provider: ConfigProvider, target: &str) -> bool {
    let command = match provider {
        ConfigProvider::Hyprlang => format!("dispatch workspace {target}"),
        ConfigProvider::Lua => format!(
            "dispatch hl.dsp.focus({{ workspace = {} }})",
            lua_string(target)
        ),
    };

    request(&command).is_some_and(|reply| reply.starts_with("ok"))
}

// quote a string for lua, escaping backslashes, quotes and control characters
fn lua_string(text: &str) -> String {
    let mut quoted = String::from("\"");

    for character in text.chars() {
        match character {
            '\\' => quoted.push_str("\\\\"),
            '"' => quoted.push_str("\\\""),
            '\n' => quoted.push_str("\\n"),
            '\r' => quoted.push_str("\\r"),
            '\t' => quoted.push_str("\\t"),
            control if control.is_control() => quoted.push_str(&format!("\\{:03}", control as u32)),
            other => quoted.push(other),
        }
    }

    quoted.push('"');

    quoted
}

pub fn focus_workspace(id: i64) {
    let Some(target) = target_of(id) else {
        return;
    };

    let cached = *HYPRLAND_CONFIG_PROVIDER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);

    // a cached syntax can go stale when hyprland restarts with another config
    if let Some(provider) = cached
        && dispatch(provider, &target)
    {
        return;
    }

    let other = match cached {
        Some(ConfigProvider::Hyprlang) => ConfigProvider::Lua,
        Some(ConfigProvider::Lua) => ConfigProvider::Hyprlang,
        None => ConfigProvider::Hyprlang,
    };

    let accepted = if dispatch(other, &target) {
        Some(other)
    } else {
        let fallback = if other == ConfigProvider::Hyprlang {
            ConfigProvider::Lua
        } else {
            ConfigProvider::Hyprlang
        };

        dispatch(fallback, &target).then_some(fallback)
    };

    let Some(accepted) = accepted else {
        return;
    };

    *HYPRLAND_CONFIG_PROVIDER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(accepted);
}

// what both dispatch forms accept, a number or name:<name>
fn target_of(id: i64) -> Option<String> {
    if id >= 0 {
        return Some(id.to_string());
    }

    /*
     * named workspaces have negative ids, and a negative
     * number here means that many workspaces back instead
     */
    let name = name_of(id)?;

    Some(format!("name:{name}"))
}

fn name_of(id: i64) -> Option<String> {
    let reply = request("j/workspaces")?;

    let workspaces: Value = serde_json::from_str(&reply).ok()?;

    for workspace in workspaces.as_array()? {
        if workspace["id"].as_i64() == Some(id) {
            return workspace["name"].as_str().map(String::from);
        }
    }

    None
}

/*
 * hyprland's event lines only name what happened, like workspace>>3,
 * so the full list is asked for again after each one
 */
pub fn listen(mut on_change: impl FnMut(Vec<Workspace>)) {
    let Some(path) = socket(".socket2.sock") else {
        return;
    };

    let Ok(stream) = UnixStream::connect(path) else {
        return;
    };

    let mut events = BufReader::new(stream).lines();

    loop {
        if let Some(list) = fetch() {
            on_change(list);
        }

        // waits for the next event, and stops when hyprland exits
        let Some(Ok(_)) = events.next() else {
            return;
        };
    }
}

fn fetch() -> Option<Vec<Workspace>> {
    let workspaces = request("j/workspaces")?;
    let monitors = request("j/monitors")?;

    parse(&workspaces, &monitors)
}

fn parse(workspaces: &str, monitors: &str) -> Option<Vec<Workspace>> {
    let workspaces: Value = serde_json::from_str(workspaces).ok()?;
    let monitors: Value = serde_json::from_str(monitors).ok()?;

    // every monitor shows one workspace, and the focused monitor's one has focus
    let mut shown = Vec::new();
    let mut focused = None;

    for monitor in monitors.as_array()? {
        let id = monitor["activeWorkspace"]["id"].as_i64()?;

        shown.push(id);

        if monitor["focused"].as_bool()? {
            focused = Some(id);
        }
    }

    let mut list = Vec::new();

    for workspace in workspaces.as_array()? {
        let id = workspace["id"].as_i64()?;
        let name = workspace["name"].as_str()?;

        // special workspaces, like the scratchpad, have no place in a bar
        if name == "special" || name.starts_with("special:") {
            continue;
        }

        // unnamed workspaces are named after their id
        let named = name != id.to_string();

        let windows = workspace["windows"].as_u64()?;

        list.push(Workspace {
            id,

            /*
             * hyprland numbers workspaces across all monitors, and that number is what users see;
             * named workspaces have negative ids and no number, kept as 0
             */
            index: id.max(0) as u32,

            name: named.then(|| name.to_string()),
            output: workspace["monitor"].as_str().map(String::from),

            active: shown.contains(&id),
            focused: focused == Some(id),

            // hyprland reports urgent windows, not workspaces
            urgent: false,

            windows: windows as u32,
        });
    }

    Some(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    // replies trimmed from hyprctl -j workspaces and hyprctl -j monitors
    #[test]
    fn reads_workspaces_and_monitors() {
        let workspaces = r#"[
            {"id":1,"name":"1","monitor":"eDP-1","windows":2},
            {"id":2,"name":"web","monitor":"HDMI-A-1","windows":0},
            {"id":4,"name":"4","monitor":"eDP-1","windows":1},
            {"id":-1337,"name":"chat","monitor":"eDP-1","windows":1},
            {"id":-98,"name":"special:scratchpad","monitor":"eDP-1","windows":1}
        ]"#;

        let monitors = r#"[
            {"name":"eDP-1","activeWorkspace":{"id":4,"name":"4"},"focused":true},
            {"name":"HDMI-A-1","activeWorkspace":{"id":2,"name":"web"},"focused":false}
        ]"#;

        let list = parse(workspaces, monitors).expect("failed to parse hyprland replies");

        assert_eq!(list.len(), 4);

        assert_eq!(list[0].name, None);
        assert_eq!(list[0].windows, 2);
        assert!(!list[0].active);

        assert_eq!(list[1].name.as_deref(), Some("web"));
        assert!(list[1].active);
        assert!(!list[1].focused);

        assert_eq!(list[2].index, 4);
        assert!(list[2].focused);

        // named workspaces keep their negative id, only the special one is dropped
        assert_eq!(list[3].id, -1337);
        assert_eq!(list[3].index, 0);
        assert_eq!(list[3].name.as_deref(), Some("chat"));
    }

    #[test]
    fn lua_workspace_names_are_quoted_safely() {
        assert_eq!(lua_string("3"), "\"3\"");
        assert_eq!(lua_string("a\"b\\c\nd"), "\"a\\\"b\\\\c\\nd\"");
    }
}
