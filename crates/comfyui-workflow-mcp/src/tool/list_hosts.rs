use rmcp::model::{CallToolResult, JsonObject, Tool};
use rmcp::schemars;
use rmcp::schemars::JsonSchema;
use serde_json::{Value as Json, json};

use comfyui_workflow_config::Descriptions;
use comfyui_workflow_core::list_hosts as core_list_hosts;

use super::{input_schema, json_result, with_success_or_errors_schema};

#[derive(JsonSchema)]
struct ListHostsArgs {}

pub(super) fn call(_arguments: JsonObject) -> CallToolResult {
    json_result(core_list_hosts())
}

pub(super) fn tool(descriptions: &Descriptions) -> Tool {
    with_success_or_errors_schema(
        Tool::new(
            "list_hosts",
            descriptions.list_hosts_tool.clone(),
            input_schema::<ListHostsArgs>(&[]),
        ),
        output_schema(),
    )
}

fn output_schema() -> Json {
    json!({
        "type": "object",
        "properties": {
            "hosts": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "name": { "type": "string", "description": "Host name." },
                        "description": { "type": "string", "description": "Host description." }
                    },
                    "required": ["name", "description"],
                    "additionalProperties": false
                }
            },
            "hint": { "type": "string", "description": "Suggested next step for the caller." }
        },
        "required": ["hosts", "hint"],
        "additionalProperties": false
    })
}
