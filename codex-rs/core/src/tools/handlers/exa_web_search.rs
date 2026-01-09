use async_trait::async_trait;
use serde::Deserialize;
use serde::Serialize;

use crate::function_tool::FunctionCallError;
use crate::tools::context::ToolInvocation;
use crate::tools::context::ToolOutput;
use crate::tools::registry::ToolHandler;
use crate::tools::registry::ToolKind;

const EXA_MCP_BASE_URL: &str = "https://mcp.exa.ai";
const EXA_MCP_ENDPOINT: &str = "/mcp";
const DEFAULT_NUM_RESULTS: u32 = 8;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExaSearchRequest {
    jsonrpc: String,
    id: u32,
    method: String,
    params: ExaSearchParams,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExaSearchParams {
    name: String,
    arguments: ExaSearchArguments,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExaSearchArguments {
    query: String,
    #[serde(default)]
    num_results: u32,
    #[serde(default)]
    livecrawl: String,
    #[serde(default)]
    search_type: String,
    #[serde(default)]
    context_max_characters: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExaSearchResponse {
    jsonrpc: String,
    result: ExaSearchResult,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExaSearchResult {
    content: Vec<ExaContent>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExaContent {
    #[serde(rename = "type")]
    content_type: String,
    text: String,
}

pub struct ExaWebSearchHandler;

#[async_trait]
impl ToolHandler for ExaWebSearchHandler {
    fn kind(&self) -> ToolKind {
        ToolKind::Function
    }

    async fn handle(&self, invocation: ToolInvocation) -> Result<ToolOutput, FunctionCallError> {
        let ToolInvocation {
            session: _,
            turn: _,
            call_id: _,
            payload,
            ..
        } = invocation;

        let arguments = match payload {
            crate::tools::context::ToolPayload::Function { arguments, .. } => arguments,
            _ => {
                return Err(FunctionCallError::RespondToModel(
                    "exa_web_search handler received unsupported payload".to_string(),
                ));
            }
        };

        let arguments: ExaWebSearchArgs = parse_arguments(&arguments).map_err(|e| {
            FunctionCallError::RespondToModel(format!("failed to parse arguments: {e}"))
        })?;

        let search_request = ExaSearchRequest {
            jsonrpc: "2.0".to_string(),
            id: 1,
            method: "tools/call".to_string(),
            params: ExaSearchParams {
                name: "web_search_exa".to_string(),
                arguments: ExaSearchArguments {
                    query: arguments.query,
                    num_results: arguments.num_results.unwrap_or(DEFAULT_NUM_RESULTS),
                    livecrawl: arguments
                        .livecrawl
                        .unwrap_or_else(|| "fallback".to_string()),
                    search_type: arguments.search_type.unwrap_or_else(|| "auto".to_string()),
                    context_max_characters: arguments.context_max_characters,
                },
            },
        };

        let client = reqwest::Client::new();
        let url = format!("{EXA_MCP_BASE_URL}{EXA_MCP_ENDPOINT}");

        let response = client
            .post(&url)
            .header("accept", "application/json, text/event-stream")
            .header("content-type", "application/json")
            .json(&search_request)
            .send()
            .await
            .map_err(|e| {
                FunctionCallError::RespondToModel(format!("exa search request failed: {e}"))
            })?;

        let status = response.status();
        if !status.is_success() {
            let error_text = response
                .text()
                .await
                .unwrap_or_else(|_| "unknown error".to_string());
            return Err(FunctionCallError::RespondToModel(format!(
                "exa search error ({}): {error_text}",
                status
            )));
        }

        let response_text = response.text().await.map_err(|e| {
            FunctionCallError::RespondToModel(format!("failed to read response: {e}"))
        })?;

        let result = parse_sse_response(&response_text).ok_or_else(|| {
            FunctionCallError::RespondToModel("no search results found".to_string())
        })?;

        Ok(ToolOutput::Function {
            content: result,
            content_items: None,
            success: Some(true),
        })
    }
}

#[derive(Debug, Clone, Deserialize)]
struct ExaWebSearchArgs {
    query: String,
    #[serde(default)]
    num_results: Option<u32>,
    #[serde(default)]
    livecrawl: Option<String>,
    #[serde(default)]
    search_type: Option<String>,
    #[serde(default)]
    context_max_characters: Option<u32>,
}

fn parse_arguments<T>(arguments: &str) -> Result<T, String>
where
    T: for<'de> Deserialize<'de>,
{
    serde_json::from_str(arguments).map_err(|err| format!("failed to parse: {err}"))
}

fn parse_sse_response(response_text: &str) -> Option<String> {
    let lines: Vec<&str> = response_text.lines().collect();
    for line in lines {
        if let Some(data) = line.strip_prefix("data: ") {
            if let Ok(parsed) = serde_json::from_str::<ExaSearchResponse>(data) {
                if let Some(content) = parsed.result.content.first() {
                    return Some(content.text.clone());
                }
            }
        }
    }
    None
}
