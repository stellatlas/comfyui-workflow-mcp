use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, Tool};
use rmcp::schemars;
use rmcp::schemars::JsonSchema;
use rmcp::{ErrorData, tool, tool_router};
use serde::Deserialize;

use comfyui_workflow_config::Descriptions;
use comfyui_workflow_core::list_hosts as core_list_hosts;

use crate::output;

use super::{Server, args_schema};

#[derive(Debug, Deserialize, JsonSchema)]
struct ListHostsArgs {}

#[tool_router(router = list_hosts_router, vis = "pub(super)")]
impl Server {
    #[tool]
    async fn list_hosts(
        &self,
        Parameters(_args): Parameters<ListHostsArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        Ok(match core_list_hosts() {
            Ok(body) => output::text(body),
            Err(err) => output::fail(err),
        })
    }
}

pub(super) fn tool(descriptions: &Descriptions) -> Tool {
    Tool::new(
        "list_hosts",
        descriptions.list_hosts_tool.clone(),
        args_schema::<ListHostsArgs>(&[]),
    )
}
