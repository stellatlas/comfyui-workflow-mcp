use rmcp::model::{CallToolResult, JsonObject, Tool};
use rmcp::schemars;
use rmcp::schemars::JsonSchema;
use rmcp::{ErrorData, tool, tool_router};
use serde::Deserialize;
use serde_json::json;

use comfyui_workflow_config::Descriptions;
use comfyui_workflow_core::get_workflow_params as core_get_workflow_params;

use crate::output::{self, with_discovery_output_schema};

use super::{Server, args_schema, parse_args};

#[derive(Debug, Deserialize, JsonSchema)]
struct GetWorkflowParamsArgs {
    host_name: String,
    workflow_name: String,
}

#[tool_router(router = get_workflow_params_router, vis = "pub(super)")]
impl Server {
    #[tool]
    async fn get_workflow_params(
        &self,
        arguments: JsonObject,
    ) -> Result<CallToolResult, ErrorData> {
        let args = match parse_args::<GetWorkflowParamsArgs>(arguments) {
            Ok(args) => args,
            Err(result) => return Ok(result),
        };
        Ok(
            match core_get_workflow_params(&args.host_name, &args.workflow_name) {
                Ok(value) => output::success(value),
                Err(err) => output::fail(vec![err]),
            },
        )
    }
}

pub(super) fn tool(descriptions: &Descriptions) -> Tool {
    let parameter = json!({
        "type": "object",
        "properties": {
            "type": {
                "type": "string",
                "enum": ["string", "integer", "float", "boolean", "file"],
                "description": "Parameter value type."
            },
            "required": {
                "type": "boolean",
                "const": true,
                "description": "Present when the parameter must be supplied."
            },
            "optional": {
                "type": "boolean",
                "const": true,
                "description": "Present when the parameter may be omitted."
            },
            "default": {
                "description": "Value used when an optional parameter is omitted."
            },
            "range": {
                "type": "array",
                "items": { "type": "number" },
                "minItems": 2,
                "maxItems": 2,
                "description": "Closed numeric interval [min, max]."
            },
            "enum": {
                "type": "array",
                "items": { "type": "string" },
                "minItems": 1,
                "description": "Allowed string values."
            },
            "description": {
                "type": "string",
                "description": "Parameter meaning and constraints."
            }
        },
        "required": ["type"],
        "additionalProperties": false
    });
    let success = json!({
        "type": "object",
        "description": "Map from parameter name to parameter schema.",
        "additionalProperties": parameter
    });
    with_discovery_output_schema(
        Tool::new(
            "get_workflow_params",
            descriptions.get_workflow_params_tool.clone(),
            args_schema::<GetWorkflowParamsArgs>(&[
                ("host_name", &descriptions.host_name_arg),
                ("workflow_name", &descriptions.workflow_name_arg),
            ]),
        ),
        success,
    )
}
