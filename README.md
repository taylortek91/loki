<p align="center">
  <img src="loki.svg" alt="loki logo" width="128">
</p>

<h1 align="center">loki</h1>

<p align="center">
  <img src="https://img.shields.io/badge/version-0.1.2-de7979" alt="version 0.1.2">
  <img src="https://img.shields.io/badge/status-experimental-7c1f1f" alt="status: experimental">
  <img src="https://img.shields.io/badge/rust-2024_edition-16151d?logo=rust&logoColor=white" alt="rust 2024 edition">
</p>

Welcome! **Loki** is a Rust library for building your own Wayland desktop shell — bars, panels, launchers, notification popups, lock screens, whatever you can imagine. You write your shell in plain Rust as a simple function that describes the window, and the `loki` command builds and runs it for you. No browser engine, no QML, no GTK underneath: just Rust drawing straight to the GPU.

Loki is a friendly fork of [amane](https://github.com/MystiaFin/amane) by [MystiaFin](https://github.com/MystiaFin), with extra widgets, keyboard focus, and a batch of input and rendering fixes. It's early (0.1) and experimental, so expect things to change and break now and then — but it's already a lovely way to build a shell.

## Documentation

The full guide is at [taylortek91.github.io/loki](https://taylortek91.github.io/loki/). It takes you from your very first shell through layout, widgets, state, input and animation, plus the built-in services for audio, network, bluetooth, notifications, workspaces and more.

If you want to know how Loki works inside, [ARCHITECTURE.md](ARCHITECTURE.md) explains a frame from start to finish and the rules the code depends on.

## Installation

Before installing, check that you have what a shell needs to run:

- a Wayland compositor that supports wlr-layer-shell, for example niri, Hyprland, Sway or river. GNOME doesn't support it, so Loki won't work there.
- a GPU with Vulkan drivers.
- a Rust toolchain with cargo, edition 2024 (Rust 1.85 or newer). Cargo has to stay on your `PATH` after the install, because `loki dev` and `loki compile` call cargo to build your shell.

### Manual installation

Clone the repo and run `install.sh`. It installs the system libraries Loki needs with pacman, apt or dnf, then installs the CLI with `cargo install --path cli --locked`:

```sh
git clone https://github.com/taylortek91/loki.git
cd loki
./install.sh
```

If your distro uses another package manager, the script stops and lists what to install yourself: a C compiler, pkg-config, wayland, libxkbcommon, fontconfig, freetype, expat, vulkan-loader, libpulseaudio and linux-pam, with their headers. After that, run `cargo install --path cli --locked`.

This puts `loki` in `~/.cargo/bin`, so make sure that folder is on your `PATH` too.

### NixOS (flake)

Add loki to your flake inputs, then add its package to your system packages:

```nix
inputs.loki.url = "github:taylortek91/loki";
```

```nix
environment.systemPackages = [ inputs.loki.packages.x86_64-linux.default ];
```

or install it into your profile:

```sh
nix profile install github:taylortek91/loki
```

## Getting started

Your shell lives in `~/.config/loki/src/main.rs` by default (or `$XDG_CONFIG_HOME/loki` if you set `XDG_CONFIG_HOME`). `loki new` creates a small starter shell for you, and `loki dev` builds it, runs it, and rebuilds it every time you save a file:

```sh
loki new
loki dev
```

Here is what that starter shell looks like — a 30 pixel blue bar at the top of the screen with some text in it:

```rust
use loki::{App, Color, Full, Layer, LayerWindow, Parent, Rectangle, Text, Vertical};

fn main() {
    App::new().window(view).run();
}

fn view() -> LayerWindow {
    LayerWindow::new()
        .width(Full)
        .height(30.0)
        .anchor_vertical(Vertical::Top)
        .layer(Layer::Top)
        .child(
            Rectangle::new()
                .width(Parent)
                .height(Parent)
                .fill(Color::BLUE)
                .child(Text::new("hello world").size(20.0).color(Color::WHITE)),
        )
}
```

A view is just a function. Whenever something it shows changes, Loki runs it again, draws the new tree, and throws the old one away. That means the screen is always a direct picture of your data — there is no second copy of the truth to keep in sync, and no widget bookkeeping to get wrong.

## What Loki adds over amane

Loki keeps everything that makes amane lovely and adds a few things that real shells kept asking for:

- **Keyboard focus and navigation.** Make any `Rectangle` a Tab stop with `.focusable()`, move through focusable rectangles and text inputs with Tab and Shift+Tab (BackTab), draw a focus ring with `.focus_border()`, and handle keys with `.on_focus_key()` or activate with Enter and Space. `ScrollArea` scrolls focused widgets into view, and text inputs can be named at runtime.
- **More shell-ready widgets.** `Menu` with submenus, shortcuts, disabled items and keyboard control; `Tooltip`; `Popup` for in-window overlays plus real `xdg_popup` menus; `Icon` straight from the desktop icon theme; border styling; backdrop blur (`background_blur()`) where the compositor supports `ext-background-effect-v1`; and `.on_drag_end()` so widgets know when a drag finishes.
- **Per-window widget state.** A small `State` store that keeps things like a menu's open path or an input's text between frames, keyed by type and name, scoped to its window. Entries that stop being used are dropped automatically, so widgets stay simple while views stay immediate.
- **Fixes that matter day to day.** Input-region-only updates now reach the compositor even when nothing else changed; hover is found again when layout moves; drags notify their widget when they end; hidden windows still run their view; animation frame flags are tracked per thread for concurrent frames.
- **Testing and polish.** Enable the `testing` feature to build frames and simulate pointer and keyboard input without a compositor, snapshot tests cover the renderer's command output, and CI checks formatting, clippy with warnings denied, every target, a build with no default features, and the library tests. Every public item is documented, and the built-in `audio`, `dbus` and `lock` services are optional cargo features if you want a leaner build. `Row`, `Column` and `Stack` also gained `.child()`.

Loki also merges updates from upstream amane, so features like clipboard history, per-app volume and MPRIS media refresh are here too.

## Commands

| Command | What it does |
|---|---|
| `loki new` | Create a starter shell, asking where to put it (Enter uses `~/.config/loki`). Give a folder to skip the question: `loki new ~/dotfiles/loki`. Add `--example` for a fuller bar split over several files. Never overwrites existing files. |
| `loki target` | Show or set the folder your shell lives in, when it's not `~/.config/loki`. The folder needs a `src/main.rs`: `loki target ~/dotfiles/loki`. |
| `loki dev` | Build and run your shell, then rebuild and restart it on every save. If a build fails, the old shell keeps running while you fix the error. |
| `loki compile` | Build your shell and save it as `~/.cache/loki/loki-shell`, without starting it. `--restart` also restarts the running shell with the new build. |
| `loki run` | Start the compiled shell in the background. It never builds, so run `loki compile` after editing your shell. Refuses to start if one is already running. |
| `loki restart` | Stop the shell started by `loki run` and start the freshly compiled one. Leaves a shell from `loki dev` alone. |
| `loki clean` | Delete the build output (often close to 1 GB) while keeping the compiled shell. Asks first; `--yes` skips the question. |
| `loki ipc call <name> [args...]` | Call an IPC handler in the running shell. |

`loki startup` still works for now, but it's deprecated. Use `loki new`.

## Learn more

- [The Loki Guide](https://taylortek91.github.io/loki/) — the full walkthrough.
- [examples/](examples/) — one small, runnable program per feature.
- [ARCHITECTURE.md](ARCHITECTURE.md) — how Loki works inside.
- [CONTRIBUTING.md](CONTRIBUTING.md) — how to help out.

## Credit and license

Loki is a fork of [amane](https://github.com/MystiaFin/amane), created by [MystiaFin](https://github.com/MystiaFin). The original library, API, documentation and most of the code are their work, and we're very grateful for it. Thanks also to everyone who has contributed to amane and to this fork.

Both projects are released under the MIT License. The original copyright notice, Copyright (c) 2026 MystiaFin, is kept in [LICENSE](LICENSE).

Happy shell building! We're glad you're here.
