use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, Tool};
use rmcp::schemars;
use rmcp::schemars::JsonSchema;
use rmcp::{ErrorData, tool, tool_router};
use serde::Deserialize;

use comfyui_workflow_config::Descriptions;
use comfyui_workflow_core::get_workflow_params as core_get_workflow_params;

use crate::output;

use super::{Server, args_schema};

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
        Parameters(args): Parameters<GetWorkflowParamsArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        Ok(
            match core_get_workflow_params(&args.host_name, &args.workflow_name) {
                Ok(body) => output::text(body),
                Err(err) => output::fail(err),
            },
        )
    }
}

pub(super) fn tool(descriptions: &Descriptions) -> Tool {
    Tool::new(
        "get_workflow_params",
        descriptions.get_workflow_params_tool.clone(),
        args_schema::<GetWorkflowParamsArgs>(&[
            ("host_name", &descriptions.host_name_arg),
            ("workflow_name", &descriptions.workflow_name_arg),
        ]),
    )
}
