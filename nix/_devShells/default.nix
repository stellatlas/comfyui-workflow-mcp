{
  pkgs,
}:

let
  inherit (pkgs.dprint-plugins)
    dprint-plugin-json
    dprint-plugin-toml
    ;

  dprintSettings = pkgs.writeText "dprint.json" (
    builtins.toJSON {
      includes = [
        "**/*.json"
        "**/*.jsonc"
        "**/*.toml"
      ];
      plugins = [
        "${dprint-plugin-json}/plugin.wasm"
        "${dprint-plugin-toml}/plugin.wasm"
      ];
    }
  );
in
pkgs.mkShell {
  buildInputs = with pkgs; [
    aws-lc
  ];

  packages = with pkgs; [
    cargo
    clippy
    dprint
    just
    just-lsp
    mcp-nixos
    nixd
    nixfmt
    nixfmt-tree
    pkg-config
    rom
    rust-analyzer
    rustc
    rustfmt
  ];

  shellHook = ''
    export AWS_LC_SYS_USE_SYSTEM=1

    export STELLATLAS_CACHE_PATH="$PWD/.home/cache"
    export STELLATLAS_CONFIG_PATH="$PWD/.home/config"
    export STELLATLAS_SHARE_PATH="$PWD/.home/share"
    export STELLATLAS_STATE_PATH="$PWD/.home/state"

    ln -sfn ${dprintSettings} dprint.json
  '';
}
