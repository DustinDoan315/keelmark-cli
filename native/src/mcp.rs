use super::{check, Check, VERSION};
use rmcp::{
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::{CallToolResult, Content, ServerCapabilities, ServerInfo},
    schemars, tool, tool_handler, tool_router, ServerHandler, ServiceExt,
};
use std::path::PathBuf;
#[derive(Clone)]
struct Server {
    tool_router: ToolRouter<Self>,
}
#[derive(serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
struct Request {
    /// Absolute path to the app folder
    project_dir: Option<PathBuf>,
    /// JSON file of snapshots instead of a folder
    snapshots_path: Option<PathBuf>,
}
#[tool_router]
impl Server {
    #[tool(
        description = "Check an app folder and its latest IPA/AAB or supplied snapshots. Read-only. Returns findings and skipped checks."
    )]
    fn run_check(
        &self,
        Parameters(r): Parameters<Request>,
    ) -> Result<CallToolResult, rmcp::ErrorData> {
        if r.project_dir.is_none() && r.snapshots_path.is_none() {
            return Ok(CallToolResult::error(vec![Content::text(
                "Pass projectDir (the app folder) or snapshotsPath.",
            )]));
        }
        Ok(
            match check(
                Check {
                    project: r.project_dir,
                    snapshots: r.snapshots_path,
                    ..Default::default()
                },
                true,
            ) {
                Ok(data) => CallToolResult::success(vec![Content::text(format!("{data:#}"))]),
                Err(e) => CallToolResult::error(vec![Content::text(e)]),
            },
        )
    }
}
#[tool_handler]
impl ServerHandler for Server {
    fn get_info(&self) -> ServerInfo {
        let mut info = ServerInfo {
            capabilities: ServerCapabilities::builder().enable_tools().build(),
            ..Default::default()
        };
        info.server_info.name = "keelmark".into();
        info.server_info.version = VERSION.into();
        info
    }
}
pub fn serve() -> Result<(), String> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?
        .block_on(async {
            let server = Server {
                tool_router: Server::tool_router(),
            }
            .serve(rmcp::transport::stdio())
            .await
            .map_err(|e| e.to_string())?;
            server.waiting().await.map_err(|e| e.to_string())?;
            Ok(())
        })
}
