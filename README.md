# comfyui-workflow-mcp

<p align="center">
  <a href="README.md"><strong>English</strong></a> |
  <a href="docs/zh-cn/README.md"><strong>简体中文</strong></a>
</p>

`comfyui-workflow-mcp` is a ComfyUI MCP (stdio) server designed for both human troubleshooting and rule-based AI agent calls. It exposes available ComfyUI hosts, workflows, and parameter requirements as tools so callers can inspect them before running a workflow, including uploading files, submitting jobs, waiting for completion, and downloading results.

## MCP features

MCP provides the following tools:

| Tool | Purpose |
| --- | --- |
| `list_hosts` | List configured ComfyUI hosts |
| `list_workflows` | List workflows on a host |
| `get_workflow_params` | Show which parameters a workflow requires and their formats |
| `run` | Run a workflow and return the run directory, generated files, and errors |

- **Live updates**: The server keeps no runtime state and reloads configuration and the host list and rescans workflow directories on every tool call, so changes take effect on the next call. `log_level` and `paths.logs_dir` only take effect at startup and require a restart after changing them.
- **Parameter validation**: Every parameter maps to an exact value in the workflow JSON instead of relying on fragile or duplicated node titles. Missing parameters, unknown parameters, and type, range, or enum errors are all returned at once; failed validation does not create an empty directory first.
- **Run directory**: After parameter validation and local file preparation, each run uses its own timestamped directory containing the effective input snapshot `recipe.json`, the parsed `workflow.json` that is actually submitted, and the output files. Within a single run, identical files are uploaded only once, and output files are numbered in order.
- **Uniform tool results**: Every tool returns JSON in `structuredContent` and compact JSON in `content[0].text`; failures set `isError` to `true` and a non-empty `errors` array. `run` returns the actual `output_dir` and existing `files` on success; on failure, an existing run directory still returns its `output_dir`, and existing files are returned as `files`. Failed downloads are never listed.
- **Timeouts and retries**: Each run shares one overall timeout from upload through polling and download. Upload, polling, and download stages retry retryable transient transport or HTTP errors up to 4 attempts; submission and responses already parsed into a JSON error body are not retried. ComfyUI error content is preserved as much as possible: JSON errors are formatted, and non-JSON HTTP responses are capped at 500 bytes.
- **Parameter reuse**: Pass a JSON template via `recipe_file`, or reuse a previous run's `recipe.json` and change only the necessary parameters; merged values are still validated against the workflow.
- **Logging**: stdout carries only MCP protocol messages, while logs are written to both stderr and `<logs_dir>/server.log`; configuration or workflow errors report the failing file, with line numbers for workflow manifests.

## ComfyUI server requirements

This MCP server talks to ComfyUI through its HTTP API.

- **Workflow execution**: requires **ComfyUI v0.0.1 or later** and uses file upload, prompt submission, history polling, and output download endpoints. These endpoints and required fields exist in v0.0.1 and remain available in v0.50.0; older unversioned snapshots are not covered.
- **Workflow exploration**: also uses v0.0.1 as the minimum version, with endpoints such as `/object_info`, `/queue`, and `/history`.
- Checked against ComfyUI v0.0.1 and v0.50.0 source and API behavior. Workflow JSON must use ComfyUI API format; the web UI's **Export (API)** produces this format, and custom nodes referenced by a workflow must be installed on the ComfyUI host.

## Installation

Only Nix environments are supported for now, via NUR or a Nix flake with Home Manager; no other installation method is provided yet. Supported systems are `x86_64-linux`, `aarch64-linux`, and `aarch64-darwin`.

### Home Manager notes

These notes apply to both NUR and Nix flake installations:

- The module reads `comfyui-workflow-mcp` from `pkgs`; if you use Home Manager as a NixOS module with `home-manager.useGlobalPkgs = true`, apply `nixpkgs.overlays` in the host configuration instead.
- `settings` is written to `$XDG_CONFIG_HOME/comfyui-workflow-mcp/config.toml`; when `settings = {}`, the file is not created and the server uses built-in defaults directly.

### NUR (Home Manager, recommended)

The package and Home Manager module are published in NUR under `knightfemale/nur-packages`. First add NUR to your flake inputs:

```nix
inputs = {
  nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  nur = {
    url = "github:nix-community/NUR";
    inputs.nixpkgs.follows = "nixpkgs";
  };
};
```

Then import the module and apply the repository overlay in your Home Manager configuration:

```nix
{
  imports = [
    inputs.nur.repos.knightfemale.modules.homeManager.comfyui-workflow-mcp
  ];

  nixpkgs.overlays = [
    inputs.nur.repos.knightfemale.overlays.default
  ];

  programs.comfyui-workflow-mcp = {
    enable = true;
    settings = {
      log_level = "info";
      paths = {
        env_file = "/run/secrets/comfyui-workflow-mcp.toml";
      };
      timings = {
        timeout_seconds = 300;
        poll_interval_ms = 1000;
      };
    };
  };
}
```

### Nix flake (Home Manager)

The project provides `packages`, `apps`, `overlays.default`, and `homeModules.default`. First add the `comfyui-workflow-mcp` input to your flake's `inputs`:

```nix
inputs = {
  comfyui-workflow-mcp.url = "github:stellatlas/comfyui-workflow-mcp";
};
```

Then enable it in your Home Manager module:

```nix
{
  imports = [
    inputs.comfyui-workflow-mcp.homeModules.default
  ];

  nixpkgs.overlays = [
    inputs.comfyui-workflow-mcp.overlays.default
  ];

  programs.comfyui-workflow-mcp = {
    enable = true;
    settings = {
      # ...
    };
  };
}
```

With the flake input, you can also start the server with `nix run github:stellatlas/comfyui-workflow-mcp`. It communicates with MCP clients over stdio, so running it directly in a terminal only waits for protocol input and should be configured in an MCP client.

### Configuring an MCP client

The server communicates with clients over stdio and accepts no command-line arguments. Point the client's launch command at the installed `comfyui-workflow-mcp` binary:

```json
{
  "mcpServers": {
    "comfyui-workflow-mcp": {
      "command": "/home/you/.nix-profile/bin/comfyui-workflow-mcp"
    }
  }
}
```

The example path `/home/you/.nix-profile/bin/comfyui-workflow-mcp` is common for standalone Home Manager; use the actual path reported by `which comfyui-workflow-mcp` after installation.

MCP client configuration formats vary slightly; consult your client's documentation. Clients use stdout as the JSON-RPC channel, while stderr carries runtime logs.

## Configuration

The server stores configuration, the host list, workflows, the output root, and logs under XDG directories by default, and each location can be customized: the main configuration is `config.toml`, ComfyUI hosts are listed in `env.toml`, and workflows live under `<workflows_dir>/<host>/`.

For default paths and details on `config.toml`, `env.toml`, workflow and hook configuration, `recipe_file`, run artifacts, and troubleshooting, see [Configuration and operations](docs/en-us/config.md).

## Skill for agents

The project includes a [comfyui-workflow-mcp skill](.agents/skills/comfyui-workflow-mcp/SKILL.md), and we recommend installing it in your agent. Once installed, the agent can query, run, and add workflows more accurately when using this MCP, reducing repeated trial and error while improving success rates and overall efficiency.

You can install it with the `skills` CLI (`-g` installs it at the user level for all projects):

```bash
npx skills add -g stellatlas/comfyui-workflow-mcp
```

You can also copy or link `.agents/skills/comfyui-workflow-mcp` into your agent's skills directory.
