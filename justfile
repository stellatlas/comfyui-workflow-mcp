build-dev *args:
    cargo build -- {{ args }}

build-nix *args:
    rom build .#default -- {{ args }}

build-release *args:
    cargo build --release -- {{ args }}

clean *args:
    cargo clean -- {{ args }}

format:
    just --fmt
    treefmt .
    cargo fmt
    dprint fmt

run-dev *args:
    just run-dev-comfyui-workflow-mcp -- {{ args }}

run-dev-comfyui-workflow-mcp *args:
    cargo run -p comfyui-workflow-mcp -- {{ args }}

run-nix *args:
    just run-nix-comfyui-workflow-mcp -- {{ args }}

run-nix-comfyui-workflow-mcp *args:
    rom run .#default -- {{ args }}

run-release *args:
    cargo run --release -p comfyui-workflow-mcp -- {{ args }}

run-release-comfyui-workflow-mcp *args:
    just run-release-comfyui-workflow-mcp -- {{ args }}

show:
    nix flake show

test:
    cargo check
    cargo test
    cargo clippy --all-targets -- --deny warnings

update:
    nix flake update
    cargo update
