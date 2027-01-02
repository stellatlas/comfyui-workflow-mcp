# Exploring ComfyUI and Adding Workflows

## 1. Start from a ComfyUI API-format workflow JSON

Before exploring remote nodes or reconstructing a graph, ask whether the user already has a ComfyUI API-format workflow JSON (for example one exported from ComfyUI Web via **Export (API)**) or can provide one. If provided, use it as the workflow file and write the matching `.toml` manifest. If no such JSON is available, explore the remote state read-only as described below.

### Remote exploration (read-only)

Remote exploration needs the host's base URL. Use it only when the user or host context provides it; otherwise ask for the URL or skip remote exploration. Use `http` or `https` without a query or fragment, and preserve any path prefix when resolving API paths:

- `GET system_stats` — optional connectivity check.
- `GET object_info` or `GET object_info/{node_class}` — inspect exact node classes and input names, types, defaults, and constraints; do not rely on memory or UI labels.
- `GET queue` or `GET history` — read-only state checks when needed.
- Never call `POST /prompt`, `/upload/image`, or other mutating endpoints to explore.

API-format workflow JSON maps node IDs to objects:

```json
{
  "10": { "class_type": "CLIPTextEncode", "inputs": { "text": "placeholder prompt" } }
}
```

Inspect the actual JSON the user provides; verify node classes and input keys with `object_info` when needed, keep links as arrays `[node_id, output_index]`, and target only scalar leaves—not link arrays or objects.

## 2. Create the workflow pair

Each workflow uses two files with the same stem:

```text
<workflows_dir>/<host>/<workflow_name>.json
<workflows_dir>/<host>/<workflow_name>.toml
```

The workflows directory is configuration-specific and is not returned by MCP tools. Use a path already provided by the user or host context; if it is unknown, ask the user. Do not guess a path.

- If you have file-write permission, create or update these files directly. Otherwise, ask the user to place them under the host directory or provide the contents for the user to save. Do not write outside the configured workflows directory.
- The host directory must match a configured host exactly. The workflow name must be a single path component with no `/`, control characters, or leading/trailing whitespace.
- A flat `.json` or `.toml` directly under `workflows_dir` is invalid, hidden files are ignored, and every JSON needs a matching TOML (and vice versa).
- Use an existing valid pair under `<workflows_dir>/<host>/` as a structural example if available.

```toml
description = "What this workflow does; appears in list_workflows."

[params.prompt]
description = "Positive prompt."
target = ["10", "inputs", "text"]
type = "string"

[params.seed]
description = "Seed; omit to randomize."
target = ["12", "inputs", "seed"]
type = "integer"
default = "random"
range = [0, 9007199254740991]

[params.image_2]
description = "Optional second reference image."
target = ["475", "inputs", "image"]
type = "file"
default = ""

[[params.image_2.hook]]
when = "default"
remove = [["459:474", "inputs", "images.image_2"]]
set = [{ target = ["459:468", "inputs", "switch"], value = false }]
```

Manifest rules:

- Keys are strict: top-level `description` (required, non-empty) and `[params.<name>]` (optional map); each parameter accepts `target`, `type`, optional `description`, `default`, `range`, `enum`, and `hook`. Unknown keys fail with an error including the filename and line number.
- `target` is a non-empty array of non-empty string segments addressing a leaf scalar in the workflow JSON (number, string, or boolean); missing paths, arrays, objects, and null are invalid.
- `type` is `string`, `integer`, `float`, `boolean`, or `file`, and must match the JSON value at `target`. `float` accepts integer JSON numbers; `file` targets a string scalar placeholder.
- There is no `required` field: a parameter with neither `default` nor `default = "random"` is required; either makes it optional.
- A default must match the type and any `range` or `enum`. `range = [min, max]` is a closed numeric interval; for `integer` parameters, both bounds must be integers between `-9007199254740991` and `9007199254740991`. `enum` is string-only. `default = "random"` requires `range` or `enum` and is not allowed for file parameters.
- A `file` parameter with `default = ""` skips upload when omitted and does not clear the workflow JSON field (hooks can still modify it). Non-empty defaults are local file paths uploaded before submission.
- Hooks (`[[params.<name>.hook]]`) modify the workflow JSON when their `when` condition matches and require a `default`. Hook keys are strict.
- `when = "default"` triggers when the parameter is omitted from the run input (`params` or recipe); a supplied value, even equal to the default, counts as supplied and does not trigger it.
- A hook must include at least one of `remove` and `set`; the other may be omitted. `remove` lists path-segment arrays to delete keys, and `set` lists `{ target = [...], value = <scalar> }` objects.
- All hook paths must exist in the original JSON. A hook cannot touch any parameter's `target` or any ancestor path of those targets; within a hook, a `set` path cannot be the same as or below a `remove` path.

Because `default = ""` leaves the original JSON field untouched, optional files commonly pair it with a `when = "default"` hook that removes the link key and flips a switch; keep conflicting `remove` and `set` changes in separate hooks.

## 3. Validate the new workflow

1. Save both files in the host directory.
2. Call `list_workflows` for the host; the workflow should appear with its description. Then call `get_workflow_params` and confirm the returned schema matches the manifest.
3. If it does not appear or parameters differ, report the issue and ask the user to check the server stderr or log file if needed. Invalid pairs are skipped and logged with the affected file or error details.

Do not run an expensive workflow just to validate files: `get_workflow_params` proves the pair parsed and validated. After the structure is correct, use `run` with minimal valid arguments only when execution is intended. When modifying an existing workflow, change only what the task requires and leave unrelated workflows untouched.
