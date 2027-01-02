use rmcp::model::{CallToolResult, JsonObject, Tool};
use rmcp::schemars;
use rmcp::schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value as Json, json};

use comfyui_workflow_config::Descriptions;
use comfyui_workflow_core::list_workflows as core_list_workflows;

use super::{deserialize_args, input_schema, json_result, with_success_or_errors_schema};

#[derive(Deserialize, JsonSchema)]
struct ListWorkflowsArgs {
    host_name: String,
}

pub(super) fn call(arguments: JsonObject) -> CallToolResult {
    let args = match deserialize_args::<ListWorkflowsArgs>(arguments) {
        Ok(args) => args,
        Err(result) => return result,
    };
    json_result(core_list_workflows(&args.host_name))
}

pub(super) fn tool(descriptions: &Descriptions) -> Tool {
    with_success_or_errors_schema(
        Tool::new(
            "list_workflows",
            descriptions.list_workflows_tool.clone(),
            input_schema::<ListWorkflowsArgs>(&[("host_name", &descriptions.host_name_arg)]),
        ),
        output_schema(),
    )
}

fn output_schema() -> Json {
    json!({
        "type": "object",
        "properties": {
            "host": { "type": "string", "description": "Host name." },
            "workflows": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "name": { "type": "string", "description": "Workflow name." },
                        "description": { "type": "string", "description": "Workflow description." }
                    },
                    "required": ["name", "description"],
                    "additionalProperties": false
                }
            },
            "hint": { "type": "string", "description": "Suggested next step for the caller." }
        },
        "required": ["host", "workflows", "hint"],
        "additionalProperties": false
    })
}
