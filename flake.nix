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
      url = "github:obeli-sk/obelisk/v0.43.0-rc.23";
      inputs = {
        nixpkgs.follows = "nixpkgs";
        flake-utils.follows = "flake-utils";
        rust-overlay.follows = "rust-overlay";
      };
    };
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
  outputs = { self, nixpkgs, flake-utils, rust-overlay, obelisk, obelisknet-local }:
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
            wasmtime.out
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
