use rmcp::model::{CallToolResult, JsonObject, Tool};
use rmcp::schemars;
use rmcp::schemars::JsonSchema;
use rmcp::{ErrorData, tool, tool_router};
use serde::Deserialize;
use serde_json::json;

use comfyui_workflow_config::Descriptions;
use comfyui_workflow_core::list_workflows as core_list_workflows;

use crate::output::{self, with_discovery_output_schema};

use super::{Server, args_schema, parse_args};

#[derive(Debug, Deserialize, JsonSchema)]
struct ListWorkflowsArgs {
    host_name: String,
}

#[tool_router(router = list_workflows_router, vis = "pub(super)")]
impl Server {
    #[tool]
    async fn list_workflows(&self, arguments: JsonObject) -> Result<CallToolResult, ErrorData> {
        let args = match parse_args::<ListWorkflowsArgs>(arguments) {
            Ok(args) => args,
            Err(result) => return Ok(result),
        };
        Ok(match core_list_workflows(&args.host_name) {
            Ok(value) => output::success(value),
            Err(err) => output::fail(vec![err]),
        })
    }
}

pub(super) fn tool(descriptions: &Descriptions) -> Tool {
    let success = json!({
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
    });
    with_discovery_output_schema(
        Tool::new(
            "list_workflows",
            descriptions.list_workflows_tool.clone(),
            args_schema::<ListWorkflowsArgs>(&[("host_name", &descriptions.host_name_arg)]),
        ),
        success,
    )
}
