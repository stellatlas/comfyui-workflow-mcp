# Configuration and operations

After installation, the following sections describe how to configure hosts, workflows, the output root, and logs. Built-in defaults are in [sim/config.toml](../../sim/config.toml), and an example host list is in [sim/env.toml](../../sim/env.toml).

## Configuration sources and precedence

Configuration applies in this order:

1. Path environment variables `STELLATLAS_*`: override values in `[paths]` and the main configuration location.
2. Main configuration `config.toml`: overrides the built-in defaults.
3. Built-in defaults: any setting not changed in `config.toml` uses these values.

The main configuration is `comfyui-workflow-mcp/config.toml` under the first non-empty base directory from `STELLATLAS_CONFIG_PATH`, `XDG_CONFIG_HOME`, or `$HOME/.config`; if the file does not exist, built-in defaults are used.

## Default paths and environment variables

The defaults for `[paths]` are defined in `sim/config.toml` and use XDG directories by default.

When one of the following environment variables is set, its value is used as a base directory, and the corresponding path moves to the `comfyui-workflow-mcp` subdirectory under it:

- `STELLATLAS_CONFIG_PATH`: main configuration `config.toml`.
- `STELLATLAS_SHARE_PATH`: host list `env.toml` and workflow directory `workflows`.
- `STELLATLAS_CACHE_PATH`: output root `output`.
- `STELLATLAS_STATE_PATH`: log directory `logs`.

## Main configuration `config.toml`

When present, `config.toml` only needs the values you want to override; all other values keep their built-in defaults. Nested settings are merged by level. Paths support:

- `${VARIABLE}` and `${VARIABLE:-default}`.
- Paths starting with `~/`.
- Relative paths: resolved relative to the directory containing the `config.toml` that declares the setting.

If `${VARIABLE}` is undefined without a `:-default` fallback, or if there are unknown settings or type errors, the program fails with an error.

```toml
log_level = "info" # trace / debug / info / warn / error

[paths]
env_file = "~/.local/share/comfyui-workflow-mcp/env.toml"
logs_dir = "~/.local/state/comfyui-workflow-mcp/logs"
output_dir = "~/.cache/comfyui-workflow-mcp/output"
workflows_dir = "~/.local/share/comfyui-workflow-mcp/workflows"

[timings]
timeout_seconds = 300
poll_interval_ms = 1000
```

- `timeout_seconds` is the total time limit for one run, covering upload, submission, polling, and download. A `timeout_seconds` argument in a `run` call overrides it, but the value must be an integer greater than 0 that fits in the system timer's representable range; larger values are rejected.
- `poll_interval_ms` is the polling interval in milliseconds for checking ComfyUI execution status.
- `[descriptions]` customizes the tool descriptions, parameter descriptions, and next-step hints shown to agents. `[messages]` customizes the message templates for validation and run errors. See `sim/config.toml` for the complete set of keys.
- Configuration, the host list, and workflows are re-read on every tool call. `log_level` and `paths.logs_dir` only take effect at startup, so restart after changing them.

## Host list `env.toml`

If `env.toml` does not exist, there is only one default host named `local` at `http://127.0.0.1:8188`. Once `env.toml` is created, the program uses only the hosts in that file and does not automatically add the built-in `local` host.

```toml
[[hosts]]
name = "local"
description = "Local ComfyUI"
base_url = "http://127.0.0.1:8188"
```

- `name` is used as a directory name; it must be a single path component and must be unique. It cannot be empty, `.`, or `..`, cannot contain `/`, NUL, or control characters, cannot have leading or trailing whitespace, and cannot exceed 255 bytes.
- `description` is required and is shown in `list_hosts` results.
- `base_url` supports only `http` or `https` and must not include `?query` or `#fragment`. It may include a path prefix; trailing slashes are normalized to exactly one trailing `/`, whether or not the input has one.
- All three fields are required. Unknown fields fail with an error, and host names are case-sensitive.

## Workflows

Workflows are stored in per-host directories, with each workflow consisting of a pair of files with the same name:

```text
<workflows_dir>/<host>/<workflow_name>.json   # ComfyUI API-format workflow JSON
<workflows_dir>/<host>/<workflow_name>.toml   # description and parameter schema
```

`<workflow_name>.json` must be a ComfyUI API-format workflow JSON. The ComfyUI web UI can produce this format with **Export (API)**; after obtaining the JSON, add a `.toml` file with the same name to declare its description and parameters.

The following is a minimal `.toml` example; replace the node IDs and field names with the values from the actual workflow:

```toml
description = "Text to image"

[params.prompt]
description = "Positive prompt"
target = ["6", "inputs", "text"]
type = "string"

[params.seed]
description = "Seed"
target = ["3", "inputs", "seed"]
type = "integer"
default = "random"
range = [0, 9007199254740991]
```

- A non-empty top-level `description` is required; parameters are declared with `[params.<name>]`.
- `target` points precisely to a fillable value in the workflow JSON; `type` can be `string`, `integer`, `float`, `boolean`, or `file`.
- Parameters without `default` that are not `default = "random"` are required. `default = "random"` requires `range` (numeric) or `enum` (string), and re-randomizes each time the caller omits the parameter.
- A `file` parameter can use `default = ""`: when omitted, no file is uploaded, and the parameter itself does not rewrite the existing value in the workflow JSON. It is usually paired with a `when = "default"` hook to remove fields or adjust links and switches.
- `hook` uses the optional `[[params.<name>.hook]]` table and requires the parameter to declare `default`; `when` supports only `"default"`, which fires when the parameter is omitted. Each hook needs at least one of `remove` or `set`: each `remove` entry is an array of path segments describing one path to delete, and each `set` entry is `{ target = [...], value = <scalar> }`.
- Every hook path must exist in the original workflow JSON. A hook cannot touch any parameter's `target` or any ancestor path of those targets; within a hook, a `set` path cannot be the same as or below a `remove` path.
- Both files must exist as a pair. Broken workflows are logged and skipped from the available list without affecting other workflows.

## Reusable parameters `recipe_file`

`run` accepts an optional JSON file `recipe_file` for storing frequently used parameters so you do not need to repeat them every time.

### Merge rules

- Explicit `run` arguments override matching fields in the recipe; `timeout_seconds` and `output_path` use configured defaults only when absent from both explicit arguments and the recipe.
- For `params`, objects on both sides merge recursively, and arrays and scalars are replaced entirely by the explicit argument. After merging, parameters are validated against the workflow definition.

### File format

The allowed top-level fields are only the following, and all are optional; after merging, `host_name` and `workflow_name` must still come from the recipe or explicit arguments:

- `host_name`, `workflow_name`: target host and workflow name.
- `params`: the parameter object passed to the workflow.
- `output_path`: output root directory for this run, following the same rules as the `run` argument `output_path`.
- `timeout_seconds`: total timeout in seconds for this run, following the same rules as the `run` argument `timeout_seconds`.

The `recipe_file` itself must satisfy these requirements:

- The path must be absolute or start with `~/`.
- The file must be a regular, UTF-8-encoded JSON object no larger than 1 MiB.
- Unknown fields or a nested `recipe_file` are rejected; an explicit `null` for a top-level field is treated as a type error.

### Reusing a previous run

Every created run directory contains a `recipe.json` recording the effective inputs. Pass its path as `recipe_file` and supply only what changes:

- `recipe.json` does not record workflow defaults, random values (such as seed), hook results, or uploaded filenames; these are in `workflow.json`. To pin a random seed, put an integer seed in the recipe or explicit arguments.
- Keys explicitly present count as supplied; missing keys stay missing, so workflow manifest defaults, random values, or hooks handle them. To stop supplying a key, use a recipe without that key, or omit `recipe_file` and pass explicit parameters; there is no delete sentinel.
- Local file paths are still local to the server and must exist on the next run; changed file contents are uploaded again.

## Run artifacts

After parameter validation and local file preparation, the server creates a run directory. Regardless of whether `recipe_file` is used, it writes the effective inputs for this run to `recipe.json` in the run directory, including `host_name`, `workflow_name`, merged `params` (local files keep their original paths; uploaded filenames are not recorded), the effective `output_path` root, and `timeout_seconds`.

The run directory structure is:

```text
<output_root>/<host>/<workflow>/<UTC YYYYMMDD-HHMMSS>[-2|-3|...]
```

If multiple runs occur within the same second, suffixes such as `-2` and `-3` are appended. A run directory typically contains:

- `recipe.json`: a snapshot of the effective inputs for this run;
- `workflow.json`: the parsed ComfyUI submission payload, including defaults, random values, hook modifications, and uploaded filenames;
- output files: named sequentially `0.<ext>`, `1.<ext>`, etc. Files that fail to download are deleted, so no partial files are kept.

Run artifacts are not cleaned up automatically; archive or delete them as needed.

## Tool result format

Every tool returns the same JSON object in `structuredContent` and as compact JSON in `content[0].text`. Success and failure are distinguished by `isError`. Failures carry a non-empty `errors: string[]`, including argument deserialization failures.

The successful results of the three discovery tools are:

- `list_hosts`: `{ "hosts": [...], "hint": "..." }`.
- `list_workflows`: `{ "host": "...", "workflows": [...], "hint": "..." }`.
- `get_workflow_params`: a top-level map from parameter name to parameter schema.

`run` returns `structuredContent: { "output_dir": "...", "files": [...] }` on success, where `files` lists the files actually present in the run directory (`recipe.json` and `workflow.json` come first, and the rest are sorted by name).

On `run` failure it sets `isError: true` and includes `errors`. If the run directory has already been created, it also returns the actual `output_dir`; if the directory already contains files, it also returns `files` and omits the field when there are no files. Parameter validation or local file preparation failures do not create a run directory.

## Logs and troubleshooting

- stdout carries only MCP protocol messages. Logs are written to both stderr and `<logs_dir>/server.log` and contain no terminal color escape codes.
- Startup logs configuration, hosts, and workflow scan results; during a run, the server logs submissions, completions, downloaded files, and the run directory. Workflows that fail to load or validate are logged with filename and line number.
- If the log directory cannot be opened, logging falls back to stderr only. At startup the output root (`paths.output_dir`) is checked for writability, and the server exits if it is not writable.
- When troubleshooting, check stderr or `<logs_dir>/server.log` first. Log files are appended and are not rotated automatically; use system log rotation for long-running deployments.
