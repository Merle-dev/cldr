{
  description = "Rust Calendar Project";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    utils.url = "github:numtide/flake-utils";
  };

  outputs = { self, nixpkgs, utils }:
    utils.lib.eachDefaultSystem (system:
      let
        pkgs = import nixpkgs { inherit system; };
      in
      {
        # This builds your executable
        packages.default = pkgs.rustPlatform.buildRustPackage {
          pname = "calendar-app";
          version = "0.1.0";
          src = ./.; # Points to your source code

          # This hash ensures the dependencies haven't changed.
          # Set this to lib.fakeSha256 first, run nix build, 
          # then replace it with the actual hash Nix provides.
          cargoSha256 = pkgs.lib.fakeSha256; 
        };

        devShells.default = pkgs.mkShell {
          buildInputs = with pkgs; [
            cargo
            rustc
          ];
        };
      });
}
