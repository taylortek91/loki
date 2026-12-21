{
  description = "Minimal Rust Wayland shell experiment";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  };

  outputs =
    { nixpkgs, ... }:
    let
      system = "x86_64-linux";

      pkgs = import nixpkgs {
        inherit system;
      };

      # loki links these, both when the cli is built and when it builds a shell
      libraries = with pkgs; [
        fontconfig
        freetype
        expat
        wayland
        libxkbcommon
        vulkan-loader
        libpulseaudio
        linux-pam
      ];
    in
    {
      packages.${system}.default = pkgs.rustPlatform.buildRustPackage {
        pname = "loki";
        version = "0.1.2";

        src = ./.;

        cargoLock.lockFile = ./Cargo.lock;

        cargoBuildFlags = [ "-p" "loki-cli" ];

        # the workspace tests need a running compositor
        doCheck = false;

        nativeBuildInputs = with pkgs; [
          pkg-config
          makeWrapper
        ];

        buildInputs = libraries;

        # the cli runs cargo on the user's config, so it carries its own toolchain;
        # pam is linked by name rather than found through pkg-config, so it needs a search path
        postFixup = with pkgs; ''
          wrapProgram $out/bin/loki \
            --prefix PATH : ${lib.makeBinPath [ cargo rustc pkg-config stdenv.cc ]} \
            --prefix PKG_CONFIG_PATH : ${lib.makeSearchPathOutput "dev" "lib/pkgconfig" libraries} \
            --prefix LIBRARY_PATH : ${lib.makeLibraryPath libraries} \
            --prefix LD_LIBRARY_PATH : ${lib.makeLibraryPath libraries}
        '';
      };

      devShells.${system}.default = pkgs.mkShell {
        nativeBuildInputs = with pkgs; [
          rustc
          cargo
          rustfmt
          clippy
          rust-analyzer

          pkg-config
        ];

        buildInputs = libraries ++ [ pkgs.wayland-protocols ];

        LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath libraries;

        packages = with pkgs; [
          wayland-utils
        ];
      };
    };
}
