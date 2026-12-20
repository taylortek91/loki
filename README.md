<p align="center">
  <img src="loki.svg" alt="loki logo" width="128">
</p>

<h1 align="center">loki</h1>

<p align="center">
  <img src="https://img.shields.io/badge/version-0.1.2-de7979" alt="version 0.1.2">
  <img src="https://img.shields.io/badge/status-experimental-7c1f1f" alt="status: experimental">
  <img src="https://img.shields.io/badge/rust-2024_edition-16151d?logo=rust&logoColor=white" alt="rust 2024 edition">
</p>

Loki is a Rust library for building Wayland desktop shells, like bars, panels and launchers. You write your shell in plain Rust, and the `loki` CLI builds and runs it for you. And it's 🚀⚡️BBLAAAZZINGGLYY FAST⚡️🚀 (so funny)

Keep in mind, Loki is still early (0.1) and experimental, so things will break and change.

## Documentation

The full guide is at [taylortek91.github.io/loki](https://taylortek91.github.io/loki/). It walks you from your first shell through layout, widgets, input and animation, plus the built-in services for audio, network, bluetooth, notifications and workspaces.

## Installation

Before installing, check that you have what a shell needs to run:

- a Wayland compositor that supports wlr-layer-shell, for example niri, Hyprland or Sway. GNOME doesn't support it, so Loki won't work there.

### Manual installation

#### 1. Install Rust

You need a Rust toolchain with cargo. Cargo has to stay on your `PATH` after the install, because `loki dev` and `loki compile` call cargo to build your config.

#### 2. Run the install script

Clone the repo and run `install.sh`. It installs the system libraries Loki needs with pacman, apt or dnf, then installs the CLI with `cargo install --path cli`:

```sh
git clone https://github.com/taylortek91/loki.git
cd loki
./install.sh
```

If your distro uses another package manager, the script stops and lists what to install yourself: a C compiler, pkg-config, wayland, libxkbcommon, fontconfig, freetype, expat, vulkan-loader, libpulseaudio and linux-pam, with their headers. After that, run `cargo install --path cli`.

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

## Commands

Your shell lives in `~/.config/loki/src/main.rs` by default. If you set `XDG_CONFIG_HOME`, Loki uses `$XDG_CONFIG_HOME/loki` instead. To keep it somewhere else, like a dotfiles repository, see `loki new` and `loki target` below.

### loki new

Creates a small starter shell. It asks where to put it: press Enter for `~/.config/loki`, or pick another folder. Give the folder on the command line to skip the question. If the shell files already exist there, it stops with an error, so it never overwrites your shell.

```sh
loki new
loki new ~/dotfiles/loki
```

For a full example bar instead, split over several files with workspace buttons for each monitor, add `--example`. It also stops if any of its files already exist.

```sh
loki new --example
```

`loki startup` still works for now, but it's deprecated. Use `loki new`.

### loki target

Tells Loki where your shell is when it's not in `~/.config/loki`, for example after you moved the folder or cloned your dotfiles on a new machine. The folder needs a `src/main.rs`. Loki remembers it on this machine, and `loki dev` and `loki compile` build from there from then on. Without a folder, it prints the one Loki uses now.

```sh
loki target ~/dotfiles/loki
loki target
```

### loki dev

Builds your shell, starts it, and then rebuilds and restarts it every time you save. If a build fails, the old shell keeps running while you fix the error.

```sh
loki dev
```

### loki compile

Builds your shell and saves it as `~/.cache/loki/loki-shell`, without starting it.

```sh
loki compile
```

`--restart` also restarts the running shell with the new build, like `loki restart`. If the build fails, the old shell keeps running.

```sh
loki compile --restart
```

### loki run

Starts the shell `loki compile` saved, in the background. Your terminal is free right away, and closing it doesn't stop the shell. It never builds, so after editing your shell, run `loki compile` first. If a shell is already running, it stops with an error instead of starting a second one.

```sh
loki run
```

### loki restart

Stops the shell `loki run` started, then starts the one `loki compile` saved. If none was running, it just starts one. It leaves the shell from `loki dev` alone.

```sh
loki restart
```

### loki clean

Deletes the build output, which is often close to 1 GB. The compiled shell stays, so `loki run` still works. The next `loki compile` or `loki dev` builds everything again from scratch, so it asks first. `--yes` skips the question.

```sh
loki clean
loki clean --yes
```

## Example

This is the starter config that `loki new` creates. It puts a 30 pixel blue bar at the top of the screen with some text in it.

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
