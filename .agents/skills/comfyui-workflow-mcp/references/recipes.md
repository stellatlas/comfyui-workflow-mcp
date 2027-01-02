# Recipes: Reusable Run Inputs

A recipe is an optional JSON file passed as `recipe_file` to supply run arguments, usually reused from an earlier run's `recipe.json`.

## Merge rules

- Explicit `run` arguments override matching fields in the recipe. `timeout_seconds` and `output_path` fall back to configured defaults only when absent from both explicit arguments and the recipe.
- For `params`, objects on both sides merge recursively, while arrays and scalars are replaced entirely by the explicit argument. After merging, parameters are validated against the workflow definition.
- `null` is not a delete sentinel; do not use `null` in a recipe.

## Reuse a previous run

Every run that creates a run directory writes its effective inputs to `recipe.json` in that run's `output_dir`. Pass that file as `recipe_file` and supply only what changes:

```json
{
  "recipe_file": "/abs/path/to/output_dir/recipe.json",
  "params": { "prompt": "a new prompt" }
}
```

- Keys explicitly present in the recipe count as supplied; missing keys stay missing, so workflow manifest defaults, random values, or hooks handle them.
- `recipe.json` records inputs, not resolved values or uploaded names. To reproduce a run's random seed, read the integer from that run's `workflow.json` and add it to explicit `params` or a custom recipe.
- To stop supplying a key, use a recipe without that key, or pass explicit `params` without `recipe_file`; there is no delete sentinel.
- Local file paths remain local to the server machine and must still exist on the next run; changed file contents are uploaded again. Recipes are portable only where those paths and host/workflow names exist.

## Write a custom recipe

If you have file-write permission, write the JSON file; otherwise ask the user to create or provide it.

```json
{
  "host_name": "<host_name>",
  "workflow_name": "<workflow_name>",
  "params": {
    "prompt": "a red apple on a wooden table"
  },
  "output_path": "~/comfy-output",
  "timeout_seconds": 300
}
```

Rules:

- The file must be a UTF-8 JSON object no larger than 1 MiB, at an absolute path or a path starting with `~/`.
- Allowed top-level keys are exactly `host_name`, `workflow_name`, `params`, `output_path`, and `timeout_seconds`. All are optional in the file, but the merged run still needs `host_name` and `workflow_name` from either the recipe or explicit arguments. An omitted `params` behaves like `{}`.
- Do not include unknown keys or a nested `recipe_file`. `params` must be an object; `output_path` and `timeout_seconds` follow the `run` argument rules.
- The merged result is validated against the workflow schema after recipe and explicit arguments are combined.

## Recipe errors

Check the recipe path and format rules above. Do not pass a run's `workflow.json` as `recipe_file`; it is the resolved prompt graph, not the recipe schema.
