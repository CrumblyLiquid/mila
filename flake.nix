# Use `nix build` to build the binary
# Use `nix develop`, then `cargo build` or `cargo run` for testing
# Modelled after this flake:
# https://github.com/leifhelm/kaleidoscope
# Original issue:
# https://discourse.nixos.org/t/finding-llvm-location-for-use-with-the-inkwell-rust-crate/30478
{
  description = "Mila compiler flake";

  inputs.nixpkgs.url = "github:nixos/nixpkgs/nixos-unstable";
  inputs.flake-utils.url = "github:numtide/flake-utils";

  outputs = { self, nixpkgs, flake-utils }:
    flake-utils.lib.eachDefaultSystem
      (system:
        let
            pkgs = nixpkgs.legacyPackages.${system};
            customBuildRustCrateForPkgs = pkgs: pkgs.buildRustCrate.override {
              defaultCrateOverrides = pkgs.defaultCrateOverrides // {
                llvm-sys = attrs: {
                  buildInputs = [ pkgs.llvmPackages_18.libllvm.dev ];
                };
                mila = attrs: {
                  nativeBuildInputs = [ pkgs.pkg-config ];
                  buildInputs = [
                    pkgs.libffi.dev
                    pkgs.libxml2.dev
                    pkgs.ncurses.dev
                    pkgs.libz.dev
                  ];
                };
              };
            };
            cargo_nix = import ./Cargo.nix {
              inherit pkgs;
              buildRustCrateForPkgs = customBuildRustCrateForPkgs;
            };
        in
          rec {
            devShell = import ./shell.nix { inherit pkgs; };
            devShells."cargo" = import ./shell.nix { inherit pkgs; devTools = false; };
            packages.mila = cargo_nix.workspaceMembers."mila".build;
            defaultPackage = packages.mila;
          }
      );
}
