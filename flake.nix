{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs = {
        nixpkgs.follows = "nixpkgs";
      };
    };
    obelisk = {
      url = "github:obeli-sk/obelisk/v0.44.0";
      inputs = {
        nixpkgs.follows = "nixpkgs";
        flake-utils.follows = "flake-utils";
        rust-overlay.follows = "rust-overlay";
      };
    };
    # The main nixpkgs revision cannot build wasmtime 51.0.1. Drop this once it includes
    # https://github.com/NixOS/nixpkgs/commit/744b0b31bd4afadd8373940b5a469712d3648516
    nixpkgs-wasmtime.url = "github:NixOS/nixpkgs/478c8314389ef60a6286b825d8ab363ab62f73bd";
    # `obelisknet-local serve` provides the database and the LLM integration locally and in tests.
    obelisknet-local = {
      url = "github:obeli-sk/obelisknet-local";
      inputs = {
        nixpkgs.follows = "nixpkgs";
        flake-utils.follows = "flake-utils";
        rust-overlay.follows = "rust-overlay";
        obelisk.follows = "obelisk";
      };
    };
  };
  outputs = { self, nixpkgs, flake-utils, rust-overlay, obelisk, obelisknet-local, nixpkgs-wasmtime }:
    flake-utils.lib.eachDefaultSystem
      (system:
        let
          overlays = [ (import rust-overlay) ];
          pkgs = import nixpkgs {
            inherit system overlays;
          };
          rustToolchain = pkgs.pkgsBuildHost.rust-bin.fromRustupToolchainFile ./rust/rust-toolchain.toml;
          commonDeps = with pkgs; [
            cargo-edit
            cargo-nextest
            gh
            just
            jq
            nodejs
            rustToolchain
            nixpkgs-wasmtime.legacyPackages.${system}.wasmtime.out
            yq-go
            # e2e tests
            openssl
            curlMinimal
            python3
          ];
          withObelisk = commonDeps ++ [ obelisk.packages.${system}.default ]
            # obelisknet-local builds for x86_64 and aarch64 Linux and aarch64 macOS.
            ++ pkgs.lib.optional (obelisknet-local.packages ? ${system})
              obelisknet-local.packages.${system}.default;
        in
        {
          devShells.noObelisk = pkgs.mkShell {
            nativeBuildInputs = commonDeps;
          };
          devShells.default = pkgs.mkShell {
            nativeBuildInputs = withObelisk;
          };
          devShells.cloudflared = pkgs.mkShell {
            nativeBuildInputs = withObelisk ++ [ pkgs.cloudflared ];
          };

        }
      );
}
