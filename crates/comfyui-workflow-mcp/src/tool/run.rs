use rmcp::model::{CallToolResult, JsonObject, Tool};
use rmcp::schemars;
use rmcp::schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value as Json, json};

use comfyui_workflow_config::Descriptions;
use comfyui_workflow_core::{RunRequest, execute};

use super::{deserialize_args, input_schema, run_outcome, with_raw_output_schema};

#[derive(Deserialize, JsonSchema)]
struct RunToolArgs {
    host_name: Option<String>,
    workflow_name: Option<String>,
    recipe_file: Option<String>,
    params: Option<Map<String, Json>>,
    output_path: Option<String>,
    timeout_seconds: Option<u64>,
}

impl From<RunToolArgs> for RunRequest {
    fn from(args: RunToolArgs) -> Self {
        Self {
            host_name: args.host_name,
            workflow_name: args.workflow_name,
            recipe_file: args.recipe_file,
            params: args.params,
            output_path: args.output_path,
            timeout_seconds: args.timeout_seconds,
        }
    }
}

pub(super) async fn call(arguments: JsonObject) -> CallToolResult {
    let args = match deserialize_args::<RunToolArgs>(arguments) {
        Ok(args) => args,
        Err(result) => return result,
    };
    run_outcome(execute(args.into()).await)
}

pub(super) fn tool(descriptions: &Descriptions) -> Tool {
    with_raw_output_schema(
        Tool::new(
            "run",
            descriptions.run_tool.clone(),
            input_schema::<RunToolArgs>(&[
                ("host_name", &descriptions.host_name_arg),
                ("workflow_name", &descriptions.workflow_name_arg),
                ("params", &descriptions.params_arg),
                ("recipe_file", &descriptions.recipe_file_arg),
                ("output_path", &descriptions.output_path_arg),
                ("timeout_seconds", &descriptions.timeout_seconds_arg),
            ]),
        ),
        output_schema(),
    )
}

fn output_schema() -> Json {
    json!({
        "type": "object",
        "properties": {
            "output_dir": {
                "type": "string",
                "description": "Absolute path of the run directory when it exists."
            },
            "files": {
                "type": "array",
                "items": { "type": "string" },
                "description": "File names actually present in `output_dir`, including metadata files when written."
            },
            "errors": {
                "type": "array",
                "items": { "type": "string" },
                "description": "Errors rendered from configured templates; absent on success."
            }
        }
    })
}
