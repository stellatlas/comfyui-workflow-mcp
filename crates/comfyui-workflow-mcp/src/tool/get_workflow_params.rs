use rmcp::model::{CallToolResult, JsonObject, Tool};
use rmcp::schemars;
use rmcp::schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value as Json, json};

use comfyui_workflow_config::Descriptions;
use comfyui_workflow_core::get_workflow_params as core_get_workflow_params;

use super::{deserialize_args, input_schema, json_result, with_success_or_errors_schema};

#[derive(Deserialize, JsonSchema)]
struct GetWorkflowParamsArgs {
    host_name: String,
    workflow_name: String,
}

pub(super) fn call(arguments: JsonObject) -> CallToolResult {
    let args = match deserialize_args::<GetWorkflowParamsArgs>(arguments) {
        Ok(args) => args,
        Err(result) => return result,
    };
    json_result(core_get_workflow_params(
        &args.host_name,
        &args.workflow_name,
    ))
}

pub(super) fn tool(descriptions: &Descriptions) -> Tool {
    with_success_or_errors_schema(
        Tool::new(
            "get_workflow_params",
            descriptions.get_workflow_params_tool.clone(),
            input_schema::<GetWorkflowParamsArgs>(&[
                ("host_name", &descriptions.host_name_arg),
                ("workflow_name", &descriptions.workflow_name_arg),
            ]),
        ),
        output_schema(),
    )
}

fn output_schema() -> Json {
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
    json!({
        "type": "object",
        "description": "Map from parameter name to parameter schema.",
        "additionalProperties": parameter
    })
}
