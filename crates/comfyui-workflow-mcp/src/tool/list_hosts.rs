use rmcp::model::{CallToolResult, JsonObject, Tool};
use rmcp::schemars;
use rmcp::schemars::JsonSchema;
use rmcp::{ErrorData, tool, tool_router};
use serde::Deserialize;
use serde_json::json;

use comfyui_workflow_config::Descriptions;
use comfyui_workflow_core::list_hosts as core_list_hosts;

use crate::output::{self, with_discovery_output_schema};

use super::{Server, args_schema};

#[derive(Debug, Deserialize, JsonSchema)]
struct ListHostsArgs {}

#[tool_router(router = list_hosts_router, vis = "pub(super)")]
impl Server {
    #[tool]
    async fn list_hosts(&self, _arguments: JsonObject) -> Result<CallToolResult, ErrorData> {
        Ok(match core_list_hosts() {
            Ok(value) => output::success(value),
            Err(err) => output::fail(vec![err]),
        })
    }
}

pub(super) fn tool(descriptions: &Descriptions) -> Tool {
    let success = json!({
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
    });
    with_discovery_output_schema(
        Tool::new(
            "list_hosts",
            descriptions.list_hosts_tool.clone(),
            args_schema::<ListHostsArgs>(&[]),
        ),
        success,
    )
}
