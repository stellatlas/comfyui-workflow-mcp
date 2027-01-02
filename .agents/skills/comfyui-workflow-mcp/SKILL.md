---
name: comfyui-workflow-mcp
description: Use comfyui-workflow-mcp to discover or run ComfyUI workflows. Use when you need to call ComfyUI to generate or edit images, audio, or video, or add or debug workflows.
---

# ComfyUI Workflow MCP

## Execution workflow

1. **Discover a host** — call `list_hosts()`.
   - Host names are exact and case-sensitive. Use only names returned by the tool.
   - If no host matches the request, ask the user which host to use; do not guess.
2. **Discover a workflow** — call `list_workflows({ host_name })`.
   - Use only workflow names returned for that host.
3. **Read the parameter schema** — call `get_workflow_params({ host_name, workflow_name })`.
   - The result is a map from parameter name to schema. Read it before calling `run`; never assume parameter names from another workflow.
   - Each parameter has one omission rule:
     - `required: true`: the parameter must be supplied.
     - `default`: value used when omitted.
     - `optional: true`: the parameter may be omitted; omission uses the workflow's omitted-value behavior (such as a random draw or hook).
   - Other fields describe constraints and meaning: `range` is a closed numeric interval `[min, max]`; `enum` is the list of allowed string values; `type` is `string`, `integer`, `float`, `boolean`, or `file`; `description` explains the parameter and its constraints.
4. **Build valid arguments**:
   - Omit optional parameters unless an override is needed. In particular, omit a random seed to randomize it; never pass a string such as `"random"`. To pin a random seed, pass an integer within its `range` (including `0`).
   - For `file` parameters, pass an absolute path or a path starting with `~/` to an existing regular file with an extension. Pass only the path; do not read or encode the file contents yourself. If an optional `file` parameter has `default: ""`, omit it to skip upload; do not pass an empty path.
   - `output_path` is an optional output root (absolute or `~/`), not the final run directory. It must be non-empty; the server creates it if missing and creates a timestamped run directory under it.
   - `timeout_seconds` must be a positive integer within the supported timer range.
   - For repeat runs, consider passing `recipe_file` (for example, a previous run's `recipe.json`) and supplying only changed arguments; read the Recipes reference below before using it.
5. **Run the workflow** — call `run(...)`:

   ```json
   {
     "host_name": "<host_name>",
     "workflow_name": "<workflow_name>",
     "params": {
       "prompt": "a red apple on a wooden table"
     }
   }
   ```

   Pass only keys listed by `get_workflow_params`; unknown keys are rejected.

6. **Check the result**:
   - Every tool returns the same JSON object in `structuredContent` and compact JSON in `content[0].text`; read either form and check the MCP result's `isError` field first.
   - On success, `run` returns `output_dir` and `files`, the authoritative list of files present there.
   - On failure, read the `errors` array in the JSON object and follow Errors and recovery.

## Errors and recovery

- Preflight failures (for example, invalid arguments, missing files, or validation errors) return errors without creating a run directory or submitting to ComfyUI. Read every entry and fix all of them before retrying with the corrected call.
- Runtime failures can happen after preflight and may leave a run directory with partial outputs. Read the error details and fix the cause before trying again; if you cannot resolve it, report it to the user.
- Do not retry an identical failing call.
- A failed run may still return `output_dir` and existing `files`; keep them for inspection rather than deleting them.

## References

- [Recipes: Reusable Run Inputs](./references/recipes.md): read before using `recipe_file`, writing or editing a recipe, or diagnosing recipe behavior.
- [Exploring ComfyUI and Adding Workflows](./references/adding-workflows.md): read before adding, importing, exploring, or debugging a workflow, or when no existing workflow fits.
