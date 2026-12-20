# Installation

Loki comes as one command, `loki`. The command carries a full copy of the library inside it. It builds your shell from your config folder, so you never set up a Cargo project yourself.

## NixOS

The repository is a flake. Its package wraps `loki` with everything it needs at build time (cargo, rustc, pkg-config, and the system libraries), so there's nothing else to install.

To try it without installing:

```sh
nix run github:taylortek91/loki -- new
```

To install it for your user:

```sh
nix profile install github:taylortek91/loki
```

To install it system-wide, add it to your flake inputs:

```nix
{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    loki = {
      url = "github:taylortek91/loki";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs = { nixpkgs, loki, ... }: {
    nixosConfigurations.your-host = nixpkgs.lib.nixosSystem {
      system = "x86_64-linux";
      modules = [
        ./configuration.nix
        {
          environment.systemPackages = [ loki.packages.x86_64-linux.default ];
        }
      ];
    };
  };
}
```

Replace `your-host` with your host's name, then rebuild.

The `follows` line builds Loki with your system's nixpkgs, so it uses the same glibc as your graphics driver. Without it, the shell can fail to find your GPU.

## Other distributions

You need a Rust toolchain, `pkg-config`, and these libraries with their development headers:

| Library | Debian / Ubuntu | Arch |
|---|---|---|
| Wayland | `libwayland-dev` | `wayland` |
| xkbcommon | `libxkbcommon-dev` | `libxkbcommon` |
| fontconfig | `libfontconfig1-dev` | `fontconfig` |
| Vulkan loader | `libvulkan1` | `vulkan-icd-loader` |
| PulseAudio client | `libpulse-dev` | `libpulse` |
| PAM | `libpam0g-dev` | `pam` |

Then build and install the command:

```sh
git clone https://github.com/taylortek91/loki
cd loki
cargo install --path cli
```

`cargo install` puts `loki` in `~/.cargo/bin`. Make sure that folder is on your `PATH`.

The `loki` command runs `cargo` every time it builds your shell, so keep the Rust toolchain installed.

## Updating

The library is copied into the `loki` command when the command is built. To get a newer Loki, update the command itself:

- NixOS: `nix profile upgrade loki`, or update the flake input and rebuild.
- Other distributions: `git pull` in the clone, then run `cargo install --path cli` again.

The next `loki compile` or `loki dev` rebuilds your shell with the new library.
