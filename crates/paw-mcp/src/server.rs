//! The MCP server: `rmcp`'s handler over [`Tools`]. rmcp speaks the protocol
//! (the handshake, the revisions, JSON-RPC on stdio); this gives it the tool
//! list, runs the calls and serves the resources.
//!
//! A tool call waits on the kernel and may measure audio, so it runs on a
//! blocking thread of the runtime. Calls take their turn on one [`Tools`],
//! as the kernel takes them one at a time anyway.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use anyhow::{Context, Result};
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ErrorCode,
    GetSkillRequestParams, GetSkillResult, Implementation, InitializeRequestParams,
    InitializeResult, ListResourceTemplatesResult, ListResourcesResult, ListSkillsResult,
    ListToolsResult, PaginatedRequestParams, ProtocolVersion, ReadResourceRequestParams,
    ReadResourceResponse, ReadResourceResult, ServerCapabilities,
};
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{ErrorData, ServerHandler, ServiceExt};
use serde_json::{Value, json};

use crate::schema;
use crate::tools::{Reply, ToolError, Tools};

/// The one protocol revision that the server speaks: no `initialize`
/// handshake, `server/discover`, and the revision and the client's
/// capabilities in the `_meta` of each request.
const VERSIONS: [ProtocolVersion; 1] = [ProtocolVersion::V_2026_07_28];

/// The scheme of the URIs of the skills' files.
const SKILL_SCHEME: &str = "skill://";

#[derive(Clone)]
pub(crate) struct PawServer {
    tools: Arc<Mutex<Tools>>,
}

impl PawServer {
    pub(crate) fn new(tools: Tools) -> Self {
        Self { tools: Arc::new(Mutex::new(tools)) }
    }

    pub(crate) fn tools(&self) -> Arc<Mutex<Tools>> {
        self.tools.clone()
    }

    /// Serve on stdin and stdout until stdin closes.
    pub(crate) async fn serve_stdio(self) -> Result<()> {
        let running = self.serve(rmcp::transport::stdio()).await.context("starting MCP")?;
        running.waiting().await.context("serving MCP")?;
        Ok(())
    }

    /// Run `job` on the tools on a blocking thread.
    async fn with_tools<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Tools) -> T + Send + 'static,
    ) -> Result<T, ErrorData> {
        let tools = self.tools.clone();
        tokio::task::spawn_blocking(move || job(&mut lock(&tools)))
            .await
            .map_err(|err| ErrorData::internal_error(err.to_string(), None))
    }
}

fn lock(tools: &Mutex<Tools>) -> MutexGuard<'_, Tools> {
    // A tool that panicked leaves nothing half done that the next call reads.
    tools.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Refuse a cursor. Each list comes whole in one page and gives no
/// `nextCursor`, so no cursor that a client sends is one of ours: the spec
/// answers an invalid cursor with "Invalid params" (-32602).
fn refuse_cursor(request: Option<&PaginatedRequestParams>) -> Result<(), ErrorData> {
    match request.and_then(|params| params.cursor.as_deref()) {
        Some(cursor) => Err(ErrorData::invalid_params(
            format!("invalid cursor `{cursor}`: the list has one page and no cursors"),
            None,
        )),
        None => Ok(()),
    }
}

/// A value of an rmcp type from the JSON it has on the wire.
fn from_json<T: serde::de::DeserializeOwned>(value: Value) -> Result<T, ErrorData> {
    serde_json::from_value(value).map_err(|err| ErrorData::internal_error(err.to_string(), None))
}

impl ServerHandler for PawServer {
    fn get_info(&self) -> InitializeResult {
        // listChanged stays false because the server sends no list_changed
        // notification. The tool list is fixed when the server starts
        // (--allow-eval). The manual's pages and the skills change only when
        // the kernel loads other extensions, and the server does not watch
        // for that.
        let capabilities: ServerCapabilities = serde_json::from_value(json!({
            "tools": { "listChanged": false },
            "resources": { "subscribe": false, "listChanged": false },
            "extensions": { rmcp::model::SKILLS_EXTENSION_ID: { "directoryRead": false } },
        }))
        .expect("the capabilities are valid");
        InitializeResult::new(capabilities)
            .with_protocol_version(VERSIONS[0].clone())
            .with_server_info(
                Implementation::new("paw-mcp", env!("CARGO_PKG_VERSION"))
                    .with_title("paw")
                    .with_website_url(env!("CARGO_PKG_REPOSITORY")),
            )
            .with_instructions(schema::INSTRUCTIONS)
    }

    fn supported_protocol_versions(&self) -> std::borrow::Cow<'static, [ProtocolVersion]> {
        std::borrow::Cow::Borrowed(&VERSIONS)
    }

    /// Refuse the handshake of the revisions before 2026-07-28, with what
    /// the client must do instead.
    async fn initialize(
        &self,
        request: InitializeRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<InitializeResult, ErrorData> {
        let client = &request.client_info;
        let asked = &request.protocol_version;
        tracing::error!(
            "{} {} asked for protocol {asked} with initialize; paw-mcp speaks {} only",
            client.name, client.version, VERSIONS[0]
        );
        Err(ErrorData::new(
            ErrorCode::UNSUPPORTED_PROTOCOL_VERSION,
            format!(
                "paw-mcp speaks MCP {0} only, which has no initialize: send server/discover, and give \
                 _meta[\"io.modelcontextprotocol/protocolVersion\"] = \"{0}\" and the client's \
                 capabilities in each request. The client asked for {asked}.",
                VERSIONS[0]
            ),
            Some(json!({ "requested": asked, "supported": VERSIONS })),
        ))
    }

    async fn list_tools(
        &self,
        request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        refuse_cursor(request.as_ref())?;
        let tools = self.with_tools(Tools::list).await?;
        Ok(ListToolsResult::with_all_items(tools))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let name = request.name.to_string();
        let args = request.arguments.map_or(Value::Null, Value::Object);
        let started = std::time::Instant::now();
        let shown = name.clone();
        let outcome = self.with_tools(move |tools| tools.call(&name, &args)).await?;
        tracing::info!(
            "{shown} {} in {} ms",
            if outcome.is_err() { "failed" } else { "done" },
            started.elapsed().as_millis()
        );
        let mut result = match outcome {
            Ok(Reply { text, data }) => {
                let mut result = CallToolResult::success(vec![ContentBlock::text(text.trim_end())]);
                result.structured_content = Some(data);
                result
            }
            Err(ToolError(text)) => {
                let mut result = CallToolResult::error(vec![ContentBlock::text(text.trim_end())]);
                result.structured_content = Some(json!({ "error": text }));
                result
            }
        };
        result.is_error = Some(result.is_error.unwrap_or(false));
        Ok(result.into())
    }

    async fn list_resources(
        &self,
        request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, ErrorData> {
        refuse_cursor(request.as_ref())?;
        let (pages, skills) = self.with_tools(|tools| (tools.resources_list(), tools.skills())).await?;
        let mut list: Vec<rmcp::model::Resource> = from_json(Value::Array(pages))?;
        list.extend(skills.resources());
        Ok(ListResourcesResult::with_all_items(list))
    }

    async fn list_resource_templates(
        &self,
        request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourceTemplatesResult, ErrorData> {
        refuse_cursor(request.as_ref())?;
        let list = lock(&self.tools).resource_templates();
        Ok(ListResourceTemplatesResult::with_all_items(from_json(Value::Array(list))?))
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResponse, ErrorData> {
        let uri = request.uri.clone();
        if uri.starts_with(SKILL_SCHEME) {
            let skills = self.with_tools(Tools::skills).await?;
            let contents = skills.read(&uri).ok_or_else(|| not_a_skill_file(&uri))?;
            return Ok(ReadResourceResult::new(vec![contents]).into());
        }
        let read = self.with_tools(move |tools| tools.resource_read(&uri)).await?;
        let value = read.map_err(|ToolError(msg)| ErrorData::resource_not_found(msg, None))?;
        let result: ReadResourceResult = from_json(value)?;
        Ok(result.into())
    }

    async fn list_skills(
        &self,
        request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListSkillsResult, ErrorData> {
        refuse_cursor(request.as_ref())?;
        let skills = self.with_tools(Tools::skills).await?;
        Ok(ListSkillsResult::with_all_items(skills.skills()))
    }

    async fn get_skill(
        &self,
        request: GetSkillRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<GetSkillResult, ErrorData> {
        let skills = self.with_tools(Tools::skills).await?;
        let skill = skills.get(&request.uri).ok_or_else(|| {
            ErrorData::invalid_params(
                format!("No skill is served at {}; skills/list gives the skills there are", request.uri),
                None,
            )
        })?;
        Ok(GetSkillResult::new(skill.clone()))
    }
}

/// The error of a read of a `skill://` URI that no skill has: the spec of
/// the skills gives "Invalid params" for a file that is not served.
fn not_a_skill_file(uri: &str) -> ErrorData {
    ErrorData::invalid_params(
        format!("No file of a skill is served at {uri}; skills/list gives each skill's files"),
        None,
    )
}
