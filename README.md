# comfyui-workflow-mcp

<p align="center">
  <a href="README.md"><strong>English</strong></a> |
  <a href="docs/zh-cn/README.md"><strong>简体中文</strong></a>
</p>

`comfyui-workflow-mcp` is a ComfyUI MCP (stdio) server designed to be friendly to both humans and AI agents. It exposes available ComfyUI hosts, workflows, and parameter requirements as tools so callers can inspect them before running a workflow, including uploading files, submitting jobs, waiting for completion, and downloading results. Configuration, errors, and run artifacts are kept clear and inspectable, making troubleshooting easy for humans and rule-based tool calls easy for agents.

## Available tools

| Tool | Purpose |
| --- | --- |
| `list_hosts` | List configured ComfyUI hosts |
| `list_workflows` | List workflows on a host |
| `get_workflow_params` | Show which parameters a workflow requires and their formats |
| `run` | Run a workflow and return the run directory, generated files, and errors |

## Highlights

- **Change configuration or add workflows without restarting**: The server keeps no runtime state and reloads configuration and the host list and rescans workflow directories on every call, so changes take effect on the next call (`log_level` and `paths.logs_dir` require a restart).
- **Clear, one-shot parameter validation**: Every parameter maps to an exact value in the workflow JSON instead of relying on fragile or duplicated node titles. Missing parameters, unknown parameters, and type/range/enum errors are all returned at once; failed validation does not create an empty directory first.
- **Complete, inspectable run records**: After parameter validation and local file preparation, each run is placed in its own timestamped directory containing the effective input snapshot `recipe.json`, the parsed `workflow.json` that is actually submitted, and the output files. Within a single run, identical files are uploaded only once, and output files are numbered in order.
- **Friendly to both humans and agents**: Tools have focused responsibilities and clear result structures; `run` returns `output_dir`, the files actually present in `files`, and `errors`, omitting empty fields and never listing files that failed to download.
- **Controllable network operations**: Each run shares one overall timeout from upload through polling and download. Upload, polling, and download stages retry retryable transient transport/HTTP errors up to 4 attempts; submission and responses already parsed into a JSON error body are not retried. ComfyUI error content is preserved as much as possible (JSON errors are formatted, while non-JSON HTTP responses are capped at 500 bytes) for easier diagnosis.
- **Parameter reuse**: Pass a JSON template via `recipe_file`, or reuse a previous run's `recipe.json` and change only the necessary parameters; merged values are still validated against the workflow.
- **Clear logs for troubleshooting**: stdout carries only MCP protocol messages, while logs are written to both stderr and `<logs_dir>/server.log`; configuration or workflow errors include filenames and line numbers.

## ComfyUI server requirements

This MCP server talks to ComfyUI through its HTTP API.

- **Workflow execution** (file upload, prompt submission, history polling, and output download): requires **ComfyUI v0.0.1 or later**. The endpoints and fields it relies on (`/upload/image`, `/prompt` with `prompt_id` and `node_errors`, `/history/{prompt_id}` with `status` and `outputs`, and `/view`) are present in v0.0.1 and remain available in v0.50.0; older unversioned snapshots are not covered.
- **Workflow exploration** (`/object_info`, `/queue`, `/history`): available from the same v0.0.1 baseline.
- **Reading the ComfyUI version from `GET /system_stats`**: `system.comfyui_version` is available from **ComfyUI v0.2.0** onward; v0.0.1–v0.1.3 still support `/system_stats` for connectivity checks but omit the version field.
- Checked against ComfyUI v0.0.1 and v0.50.0 source and API behavior. Workflows use ComfyUI API-format JSON (available from the web UI via **Export (API)**), and any custom nodes they reference must be installed on the ComfyUI host.

## Installation

Currently, only Nix environments are supported (via NUR or a Nix flake with Home Manager); no other installation method is provided yet. Supported systems are currently `x86_64-linux`, `aarch64-linux`, and `aarch64-darwin`.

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

Notes:

- The module reads `comfyui-workflow-mcp` from `pkgs`; if you use Home Manager as a NixOS module with `home-manager.useGlobalPkgs = true`, apply `nixpkgs.overlays` in the host configuration instead.
- `settings` is written to `$XDG_CONFIG_HOME/comfyui-workflow-mcp/config.toml`; when `settings = {}`, the file is not created and the server uses built-in defaults directly.
- You can also start the server with `nix run github:stellatlas/comfyui-workflow-mcp`; it communicates with MCP clients over stdio, so running it directly in a terminal only waits for protocol input and it should be configured in an MCP client.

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

The example path `/home/you/.nix-profile/bin/comfyui-workflow-mcp` is common for standalone Home Manager; use the actual path reported by `which comfyui-workflow-mcp` after installation. NixOS with Home Manager typically installs it in the system profile.

MCP client configuration formats vary slightly; consult your client's documentation. The client uses stdout as the JSON-RPC channel, while stderr carries runtime logs.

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
