//! Every tool result carries one JSON object through both `content` and `structuredContent`:
//! content-only clients parse the text block, while structured clients read the same value.
//! Success and failure share that envelope and are distinguished by `isError`;
//! failure always includes a non-empty `errors` array.

use std::sync::Arc;

use rmcp::model::{CallToolResult, ContentBlock, Tool};
use rmcp::schemars;
use rmcp::schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Value as Json, json};

use comfyui_workflow_core::{RunOutcome, RunOutput};

pub(crate) fn success(value: Json) -> CallToolResult {
    result(value, false)
}

pub(crate) fn fail(errors: Vec<String>) -> CallToolResult {
    run_failure(errors, None)
}

fn run_success(output: &RunOutput) -> CallToolResult {
    result(run_value(Some(output), &[]), false)
}

fn run_failure(errors: Vec<String>, output: Option<&RunOutput>) -> CallToolResult {
    result(run_value(output, &errors), true)
}

pub(crate) fn with_run_output_schema(tool: Tool) -> Tool {
    tool.with_output_schema::<RunOutputSchema>()
}

// Discovery success and failure shapes are disjoint, so oneOf documents both without
// pretending that missing fields are present.
pub(crate) fn with_discovery_output_schema(tool: Tool, success: Json) -> Tool {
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
    let schema = json!({
        "type": "object",
        "oneOf": [success, error]
    });
    let Json::Object(schema) = schema else {
        unreachable!("discovery output schema is an object")
    };
    tool.with_raw_output_schema(Arc::new(schema))
}

pub(crate) fn run_outcome(outcome: RunOutcome) -> CallToolResult {
    match outcome {
        RunOutcome::Success(output) => run_success(&output),
        RunOutcome::Failure { errors, output } => run_failure(errors, output.as_ref()),
    }
}

fn result(value: Json, is_error: bool) -> CallToolResult {
    let content = vec![ContentBlock::text(value.to_string())];
    let mut result = if is_error {
        CallToolResult::error(content)
    } else {
        CallToolResult::success(content)
    };
    result.structured_content = Some(value);
    result
}

// Schema-only mirror: the derive reads the field names, runtime code never constructs them.
// Every field is optional because failures may happen before a directory or files exist.
#[allow(dead_code)]
#[derive(JsonSchema)]
struct RunOutputSchema {
    /// Absolute path of the run directory when it exists.
    #[schemars(with = "String")]
    #[serde(skip_serializing_if = "Option::is_none")]
    output_dir: Option<String>,
    /// File names actually present in `output_dir`, including metadata files when written.
    #[schemars(with = "Vec<String>")]
    #[serde(skip_serializing_if = "Option::is_none")]
    files: Option<Vec<String>>,
    /// Errors rendered from configured templates; absent on success.
    #[schemars(with = "Vec<String>")]
    #[serde(skip_serializing_if = "Option::is_none")]
    errors: Option<Vec<String>>,
}

#[derive(Serialize)]
struct StructuredRun<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    output_dir: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    files: Option<&'a [String]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    errors: Option<&'a [String]>,
}

fn run_value(output: Option<&RunOutput>, errors: &[String]) -> Json {
    let files = output
        .map(|output| output.files.as_slice())
        .filter(|files| !files.is_empty());
    serde_json::to_value(StructuredRun {
        output_dir: output.map(|output| output.dir.display().to_string()),
        files,
        errors: (!errors.is_empty()).then_some(errors),
    })
    .expect("run output is serializable")
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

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
        let value = serde_json::to_value(run_success(&output(&[
            "recipe.json",
            "workflow.json",
            "0.png",
        ])))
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
        let value = serde_json::to_value(run_success(&output(&[]))).unwrap();

        assert_result(&value, false, &json!({ "output_dir": "/tmp/out" }));
    }

    #[test]
    fn run_failure_without_output_has_only_errors() {
        let value = serde_json::to_value(run_failure(vec!["boom".to_string()], None)).unwrap();

        assert_result(&value, true, &json!({ "errors": ["boom"] }));
    }

    #[test]
    fn run_failure_omits_empty_files() {
        let value = serde_json::to_value(run_failure(
            vec!["first".to_string(), "second".to_string()],
            Some(&output(&[])),
        ))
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
        let value = serde_json::to_value(run_failure(
            vec!["download failed".to_string()],
            Some(&output(&["recipe.json", "workflow.json", "0.png"])),
        ))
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
