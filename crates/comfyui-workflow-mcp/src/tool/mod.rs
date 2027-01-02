//! The tool surface is four thin MCP wrappers:
//! three discovery tools with one job each, and `run` with one entry point.
//! Their behavior lives in `core`;
//! each tool module owns its schemas and adapter, while this module owns the protocol surface.
//! The server holds no state either,
//! so every call re-reads the configuration and rescans the workflows directory.

mod get_workflow_params;
mod list_hosts;
mod list_workflows;
mod run;

use std::process::ExitCode;
use std::sync::Arc;

use rmcp::handler::server::common::schema_for_input;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, Implementation, JsonObject,
    ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
};
use rmcp::schemars::JsonSchema;
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler, ServiceExt, transport::stdio};
use serde::de::DeserializeOwned;
use serde_json::{Value as Json, json};

use comfyui_workflow_config as config;
use comfyui_workflow_core::RunOutcome;

pub(crate) async fn serve() -> ExitCode {
    let server = Server;

    // `stdio()` and not `stdio_pipes()`:
    // it works on Windows too and needs no pipe of our own.
    // stdout carries protocol only, so every log line goes to stderr.
    match server.serve(stdio()).await {
        Ok(service) => match service.waiting().await {
            Ok(_) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("MCP session error: {err}");
                ExitCode::FAILURE
            }
        },
        Err(err) => {
            eprintln!("failed to start the MCP server: {err}");
            ExitCode::FAILURE
        }
    }
}

struct Server;

impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build()).with_server_info(
            Implementation::new("comfyui-workflow-mcp", env!("CARGO_PKG_VERSION")),
        )
    }

    // Hand-written because the wording is configuration:
    // the tool descriptions and the parameter help are injected from `[descriptions]`,
    // so they can be tuned without recompiling.
    // A broken configuration falls back to the built-in text,
    // read from the same `sim/config.toml`.
    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let loaded = config::load().ok();
        let descriptions = match &loaded {
            Some(loaded) => &loaded.settings.descriptions,
            None => config::builtin_descriptions(),
        };

        // Sorted by name so repeated calls hand the client the same order.
        let mut tools = vec![
            list_hosts::tool(descriptions),
            list_workflows::tool(descriptions),
            get_workflow_params::tool(descriptions),
            run::tool(descriptions),
        ];
        tools.sort_by(|a, b| a.name.cmp(&b.name));

        Ok(ListToolsResult {
            tools,
            ..Default::default()
        })
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let arguments = request.arguments.unwrap_or_default();
        let result = match request.name.as_ref() {
            "list_hosts" => list_hosts::call(arguments),
            "list_workflows" => list_workflows::call(arguments),
            "get_workflow_params" => get_workflow_params::call(arguments),
            "run" => run::call(arguments).await,
            _ => return Err(ErrorData::invalid_params("tool not found", None)),
        };
        Ok(result.into())
    }
}

fn with_raw_output_schema(tool: Tool, schema: Json) -> Tool {
    let Json::Object(schema) = schema else {
        unreachable!("output schema is an object")
    };
    tool.with_raw_output_schema(Arc::new(schema))
}

// Discovery success and failure shapes are disjoint, so oneOf documents both without
// pretending that missing fields are present.
fn with_success_or_errors_schema(tool: Tool, success: Json) -> Tool {
    let error = json!({
        "type": "object",
        "properties": {
            "errors": {
                "type": "array",
                "items": { "type": "string" },
                "minItems": 1,
                "description": "One or more error messages."
            }
        },
        "required": ["errors"],
        "additionalProperties": false
    });
    with_raw_output_schema(
        tool,
        json!({
            "type": "object",
            "oneOf": [success, error]
        }),
    )
}

fn result(value: Json, is_error: bool) -> CallToolResult {
    let content = vec![rmcp::model::ContentBlock::text(value.to_string())];
    let mut result = if is_error {
        CallToolResult::error(content)
    } else {
        CallToolResult::success(content)
    };
    result.structured_content = Some(value);
    result
}

fn success(value: Json) -> CallToolResult {
    result(value, false)
}

fn fail(errors: Vec<String>) -> CallToolResult {
    result(json!({ "errors": errors }), true)
}

fn json_result(result: Result<Json, String>) -> CallToolResult {
    match result {
        Ok(value) => success(value),
        Err(err) => fail(vec![err]),
    }
}

fn run_outcome(outcome: RunOutcome) -> CallToolResult {
    let is_error = outcome.is_error();
    result(outcome.to_json(), is_error)
}

pub(super) fn deserialize_args<T: DeserializeOwned>(
    arguments: JsonObject,
) -> Result<T, CallToolResult> {
    serde_json::from_value(Json::Object(arguments))
        .map_err(|err| fail(vec![format!("failed to deserialize parameters: {err}")]))
}

pub(super) fn input_schema<T: JsonSchema + std::any::Any>(
    properties: &[(&str, &str)],
) -> serde_json::Map<String, Json> {
    let Ok(schema) = schema_for_input::<Parameters<T>>() else {
        return serde_json::Map::new();
    };
    let mut schema = (*schema).clone();
    for (name, description) in properties {
        if let Some(field) = schema
            .get_mut("properties")
            .and_then(Json::as_object_mut)
            .and_then(|properties| properties.get_mut(*name))
            .and_then(Json::as_object_mut)
        {
            field.insert("description".to_string(), Json::from(*description));
        }
    }
    schema
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use comfyui_workflow_core::RunOutput;
    use serde_json::json;

    use super::*;

    fn output(files: &[&str]) -> RunOutput {
        RunOutput {
            dir: PathBuf::from("/tmp/out"),
            files: files.iter().map(|name| (*name).to_string()).collect(),
        }
    }

    fn assert_result(value: &Json, is_error: bool, expected: &Json) {
        assert_eq!(value["isError"], json!(is_error));
        assert_eq!(value["structuredContent"], *expected);
        let text = value["content"][0]["text"].as_str().unwrap();
        assert_eq!(text, expected.to_string());
        assert_eq!(serde_json::from_str::<Json>(text).unwrap(), *expected);
    }

    #[test]
    fn discovery_failure_uses_the_same_json_envelope() {
        let value = serde_json::to_value(fail(vec!["boom".to_string()])).unwrap();

        assert_result(&value, true, &json!({ "errors": ["boom"] }));
    }

    #[test]
    fn run_success_keeps_text_and_adds_sparse_structured_content() {
        let value = serde_json::to_value(run_outcome(RunOutcome::Success(output(&[
            "recipe.json",
            "workflow.json",
            "0.png",
        ]))))
        .unwrap();

        assert_result(
            &value,
            false,
            &json!({
                "output_dir": "/tmp/out",
                "files": ["recipe.json", "workflow.json", "0.png"]
            }),
        );
    }

    #[test]
    fn run_success_with_empty_directory_omits_files_and_errors() {
        let value = serde_json::to_value(run_outcome(RunOutcome::Success(output(&[])))).unwrap();

        assert_result(&value, false, &json!({ "output_dir": "/tmp/out" }));
    }

    #[test]
    fn run_failure_without_output_has_only_errors() {
        let value = serde_json::to_value(run_outcome(RunOutcome::Failure {
            errors: vec!["boom".to_string()],
            output: None,
        }))
        .unwrap();

        assert_result(&value, true, &json!({ "errors": ["boom"] }));
    }

    #[test]
    fn run_failure_omits_empty_files() {
        let value = serde_json::to_value(run_outcome(RunOutcome::Failure {
            errors: vec!["first".to_string(), "second".to_string()],
            output: Some(output(&[])),
        }))
        .unwrap();

        assert_result(
            &value,
            true,
            &json!({
                "output_dir": "/tmp/out",
                "errors": ["first", "second"]
            }),
        );
    }

    #[test]
    fn run_failure_with_output_keeps_present_files_and_errors() {
        let value = serde_json::to_value(run_outcome(RunOutcome::Failure {
            errors: vec!["download failed".to_string()],
            output: Some(output(&["recipe.json", "workflow.json", "0.png"])),
        }))
        .unwrap();

        assert_result(
            &value,
            true,
            &json!({
                "output_dir": "/tmp/out",
                "files": ["recipe.json", "workflow.json", "0.png"],
                "errors": ["download failed"]
            }),
        );
    }
}
