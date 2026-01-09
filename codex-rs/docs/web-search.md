# Web Search Implementation Documentation

## Overview

This document details the web search implementations in both OpenCode and Codex-rs, including architecture, provider differences, and configuration options.

---

## OpenCode Web Search Implementation

### Architecture

OpenCode implements web search through an **Exa AI integration** via the MCP (Model Context Protocol) protocol.

#### Core Components

**File:** `opencode/packages/opencode/src/tool/websearch.ts`

The web search tool is defined using the Tool framework with the following characteristics:

- **Tool ID:** `websearch`
- **API Endpoint:** `https://mcp.exa.ai/mcp`
- **Protocol:** JSON-RPC 2.0
- **Timeout:** 25 seconds
- **Response Format:** Server-Sent Events (SSE)

#### Implementation Details

```typescript
const API_CONFIG = {
  BASE_URL: "https://mcp.exa.ai",
  ENDPOINTS: {
    SEARCH: "/mcp",
  },
  DEFAULT_NUM_RESULTS: 8,
} as const;
```

The tool makes calls to the `web_search_exa` MCP function with the following parameters:

**Parameters:**

- `query` (string, required): Web search query
- `numResults` (number, optional, default: 8): Number of search results to return
- `livecrawl` (enum, optional, default: "fallback"):
  - `"fallback"`: Use live crawling as backup if cached content unavailable
  - `"preferred"`: Prioritize live crawling
- `type` (enum, optional, default: "auto"):
  - `"auto"`: Balanced search (default)
  - `"fast"`: Quick results
  - `"deep"`: Comprehensive search
- `contextMaxCharacters` (number, optional, default: 10000): Maximum characters for context string optimized for LLMs

#### Request/Response Format

**Request (JSON-RPC 2.0):**

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "tools/call",
  "params": {
    "name": "web_search_exa",
    "arguments": {
      "query": "search query",
      "type": "auto",
      "numResults": 8,
      "livecrawl": "fallback",
      "contextMaxCharacters": 10000
    }
  }
}
```

**Response:**

```json
{
  "jsonrpc": "2.0",
  "result": {
    "content": [
      {
        "type": "text",
        "text": "search results content"
      }
    ]
  }
}
```

#### Feature Flags

**File:** `opencode/packages/opencode/src/flag/flag.ts`

Web search availability is controlled by the `OPENCODE_ENABLE_EXA` feature flag:

```typescript
export const OPENCODE_ENABLE_EXA =
  truthy("OPENCODE_ENABLE_EXA") ||
  OPENCODE_EXPERIMENTAL ||
  truthy("OPENCODE_EXPERIMENTAL_EXA");
```

#### Tool Registry Configuration

**File:** `opencode/packages/opencode/src/tool/registry.ts`

Web search tools are conditionally enabled based on provider:

```typescript
if (t.id === "codesearch" || t.id === "websearch") {
  return providerID === "opencode" || Flag.OPENCODE_ENABLE_EXA;
}
```

**Behavior:**

- Enabled by default for the `"opencode"` provider
- Requires `OPENCODE_ENABLE_EXA` flag for other providers

#### Permission System

**File:** `opencode/packages/opencode/src/config/config.ts`

Web search requires permissions configured at the agent level:

```typescript
websearch: PermissionAction.optional(),
codesearch: PermissionAction.optional(),
```

**Default Agent Permissions** (`opencode/packages/opencode/src/agent/agent.ts`):

```typescript
websearch: "allow",
codesearch: "allow",
```

#### Additional Search Capabilities

**Code Search** (`opencode/packages/opencode/src/tool/codesearch.ts`):

- Uses Exa Code API for code-specific searches
- Tool ID: `codesearch`
- Parameters: `query`, `tokensNum` (1000-50000, default: 5000)
- Timeout: 30 seconds
- Calls `get_code_context_exa` MCP function

---

## Codex-rs Web Search Implementation

### Architecture

Codex-rs implements web search through the **native OpenAI Responses API** with configurable cached/live content modes.

#### Core Components

**File:** `core/src/client_common.rs`

Web search is defined as a tool specification type:

```rust
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "type")]
pub(crate) enum ToolSpec {
    #[serde(rename = "function")]
    Function(ResponsesApiTool),
    #[serde(rename = "local_shell")]
    LocalShell {},
    #[serde(rename = "web_search")]
    WebSearch {
        #[serde(skip_serializing_if = "Option::is_none")]
        external_web_access: Option<bool>,
    },
    #[serde(rename = "custom")]
    Freeform(FreeformTool),
}
```

The `external_web_access` field determines:

- `Some(false)`: Cached content (WebSearchCached feature)
- `Some(true)`: Live content (WebSearchRequest feature)
- `None`: Web search disabled

#### Feature Flags

**File:** `core/src/features.rs`

Two feature flags control web search behavior:

```rust
pub enum Feature {
    /// Allow the model to request web searches that fetch live content.
    WebSearchRequest,
    /// Allow the model to request web searches that fetch cached content.
    /// Takes precedence over `WebSearchRequest`.
    WebSearchCached,
}
```

**Feature Specifications:**

```rust
FeatureSpec {
    id: Feature::WebSearchRequest,
    key: "web_search_request",
    stage: Stage::Stable,
    default_enabled: false,
},
FeatureSpec {
    id: Feature::WebSearchCached,
    key: "web_search_cached",
    stage: Stage::Experimental,
    default_enabled: false,
},
```

**Priority:** `WebSearchCached` takes precedence over `WebSearchRequest` when both are enabled.

#### Tool Configuration

**File:** `core/src/tools/spec.rs`

Web search tool creation logic:

```rust
// Prefer web_search_cached flag over web_search_request
if config.web_search_cached {
    builder.push_spec(ToolSpec::WebSearch {
        external_web_access: Some(false),
    });
} else if config.web_search_request {
    builder.push_spec(ToolSpec::WebSearch {
        external_web_access: Some(true),
    });
}
```

#### Protocol Support

**File:** `protocol/src/models.rs`

Web search actions are defined as an enum:

```rust
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WebSearchAction {
    Search {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        query: Option<String>,
    },
    OpenPage {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        url: Option<String>,
    },
    FindInPage {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        url: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        pattern: Option<String>,
    },
    #[serde(other)]
    Other,
}
```

**Actions:**

- `search`: Perform a web search with query
- `open_page`: Open and extract content from a specific URL
- `find_in_page`: Find a pattern within a loaded page

#### Configuration Methods

**CLI Flag** (`tui/src/cli.rs`):

```rust
/// Enable web search (off by default). When enabled, the native Responses `web_search` tool is available to the model (no per‑call approval).
#[arg(long = "search", default_value_t = false)]
pub web_search: bool,
```

**Config File** (`core/src/config/mod.rs`):

```rust
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct ToolsToml {
    #[serde(default, alias = "web_search_request")]
    pub web_search: Option<bool>,
}

impl From<ToolsToml> for Tools {
    fn from(tools_toml: ToolsToml) -> Self {
        Self {
            web_search: tools_toml.web_search,
        }
    }
}
```

**Usage:**

```bash
# CLI
codex --search

# Config.toml
[tools]
web_search = true

# Feature flags
features.web_search_request = true
features.web_search_cached = true
```

---

## Provider Differences: OpenAI vs DeepSeek

### Wire API Architecture

**File:** `core/src/model_provider_info.rs`

Codex-rs supports two wire protocols for communicating with model providers:

```rust
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WireApi {
    /// The Responses API exposed by OpenAI at `/v1/responses`.
    Responses,

    /// Regular Chat Completions compatible with `/v1/chat/completions`.
    #[default]
    Chat,
}
```

### OpenAI Provider

**Configuration:**

```rust
pub fn create_openai_provider() -> ModelProviderInfo {
    ModelProviderInfo {
        name: "OpenAI".into(),
        base_url: std::env::var("OPENAI_BASE_URL").ok().filter(|v| !v.trim().is_empty()),
        env_key: None,
        wire_api: WireApi::Responses,
        requires_openai_auth: true,
        // ...
    }
}
```

**Web Search Support:** ✅ FULLY SUPPORTED

- Uses `WireApi::Responses`
- Native `web_search` tool available
- Supports both `external_web_access: true` (live) and `external_web_access: false` (cached)
- Integrated with OpenAI's Responses API

**Auth:** OpenAI authentication flow (OAuth/login)

### DeepSeek Provider

**Configuration:**

```rust
pub fn create_deepseek_provider() -> ModelProviderInfo {
    ModelProviderInfo {
        name: "DeepSeek".into(),
        base_url: Some("https://api.deepseek.com".into()),
        env_key: Some("DEEPSEEK_API_KEY".to_string()),
        wire_api: WireApi::Chat,  // Key difference!
        requires_openai_auth: false,
        // ...
    }
}
```

**Web Search Support:** ❌ NOT SUPPORTED

- Uses `WireApi::Chat` (Chat Completions API)
- Does NOT support the `web_search` tool
- The Chat Completions API does not include web search functionality
- Model can only use function calling tools provided by DeepSeek

**Auth:** API key from `DEEPSEEK_API_KEY` environment variable

### Critical Differences Summary

| Aspect                  | OpenAI               | DeepSeek                |
| ----------------------- | -------------------- | ----------------------- |
| **Wire API**            | `WireApi::Responses` | `WireApi::Chat`         |
| **Web Search Tool**     | ✅ Native support    | ❌ Not available        |
| **external_web_access** | ✅ Configurable      | ❌ Not applicable       |
| **API Endpoint**        | `/v1/responses`      | `/v1/chat/completions`  |
| **Auth Method**         | OpenAI OAuth/login   | API key                 |
| **Env Variable**        | `OPENAI_API_KEY`     | `DEEPSEEK_API_KEY`      |
| **Web Search Features** | Live & cached modes  | N/A                     |
| **Protocol**            | Responses API schema | Chat Completions schema |

### Technical Implications

**For OpenAI:**

```rust
// Tool specification includes web_search
ToolSpec::WebSearch {
    external_web_access: Some(true), // or Some(false) for cached
}

// Events are properly handled
ResponseItem::WebSearchCall { id, action, .. } => { /* process */ }
```

**For DeepSeek:**

```rust
// No web_search tool in specification
// Only function tools are available
ToolSpec::Function(ResponsesApiTool)  // Custom function tools only

// Web search features are ignored
if config.web_search_cached {
    // This is skipped for Chat API providers
}
```

**Client Handling** (`core/src/client.rs`):

```rust
pub async fn stream(&self, prompt: &Prompt) -> Result<ResponseStream> {
    match self.provider.wire_api {
        WireApi::Responses => self.stream_responses_api(prompt).await,
        WireApi::Chat => {
            // Chat API doesn't support web_search tool
            let api_stream = self.stream_chat_completions(prompt).await?;
            // ...
        }
    }
}
```

---

## Comparison: OpenCode vs Codex-rs

### Implementation Philosophy

| Aspect            | OpenCode                     | Codex-rs                     |
| ----------------- | ---------------------------- | ---------------------------- |
| **Approach**      | External service (Exa AI)    | Native API integration       |
| **Protocol**      | MCP (Model Context Protocol) | OpenAI Responses API         |
| **Configuration** | Feature flags + provider ID  | Feature flags + wire API     |
| **Timeout**       | 25 seconds                   | Managed by Responses API     |
| **Caching**       | Via Exa AI (livecrawl param) | Via external_web_access flag |

### Feature Comparison

| Feature               | OpenCode                    | Codex-rs                        |
| --------------------- | --------------------------- | ------------------------------- |
| **Live Search**       | ✅ `livecrawl: "preferred"` | ✅ `external_web_access: true`  |
| **Cached Search**     | ✅ `livecrawl: "fallback"`  | ✅ `external_web_access: false` |
| **Search Types**      | ✅ auto/fast/deep           | ❌ Single mode                  |
| **Result Count**      | ✅ Configurable             | ❌ Fixed by API                 |
| **Context Size**      | ✅ Configurable             | ❌ Fixed by API                 |
| **OpenPage Action**   | ❌ Not in basic tool        | ✅ Supported                    |
| **FindInPage Action** | ❌ Not in basic tool        | ✅ Supported                    |
| **Code Search**       | ✅ Separate codesearch tool | ❌ Not implemented              |
| **Provider Support**  | 75+ LLM providers           | Limited by Responses API        |

### Architecture Differences

**OpenCode:**

```
User Request → WebSearchTool → JSON-RPC 2.0 → MCP Protocol → Exa AI API → SSE Response
```

**Codex-rs:**

```
User Request → ToolSpec.web_search → Responses API → OpenAI → WebSearchCall → Actions
```

### Configuration Complexity

**OpenCode:**

- Simple: `OPENCODE_ENABLE_EXA` flag
- Provider-based: Enabled for "opencode" provider by default
- Per-provider configuration through tool registry

**Codex-rs:**

- Multiple layers: CLI flags, config.toml, feature flags
- Provider-dependent: Requires `WireApi::Responses`
- Feature precedence: `WebSearchCached` > `WebSearchRequest`

---

## Provider Support Matrix

### OpenCode

| Provider           | Web Search       | Code Search      | Configuration         |
| ------------------ | ---------------- | ---------------- | --------------------- |
| opencode (default) | ✅ Default       | ✅ Default       | None required         |
| Other providers    | ⚠️ Flag required | ⚠️ Flag required | `OPENCODE_ENABLE_EXA` |
| DeepSeek           | ✅ Via Exa       | ✅ Via Exa       | Requires flag         |

### Codex-rs

| Provider | Wire API     | Web Search       | Notes                |
| -------- | ------------ | ---------------- | -------------------- |
| OpenAI   | Responses    | ✅ Full support  | Both live and cached |
| DeepSeek | Chat         | ❌ Not supported | No Responses API     |
| LMStudio | Configurable | ⚠️ If Responses  | Depends on wire_api  |
| Ollama   | Chat         | ❌ Not supported | No Responses API     |

---

## Best Practices

### When to Use OpenCode Web Search

1. **Multi-provider environments**: When supporting various LLM providers
2. **Code search needs**: When code-specific search is required
3. **Configurable search types**: When auto/fast/deep options are needed
4. **Custom result counts**: When controlling number of results is important

### When to Use Codex-rs Web Search

1. **OpenAI-focused deployments**: When only using OpenAI models
2. **Native integration**: When preferring OpenAI's built-in web search
3. **Cached content needs**: When cached results are acceptable
4. **Simpler architecture**: When avoiding external service dependencies

### Provider Selection

**Choose OpenAI provider (Codex-rs) when:**

- Web search functionality is required
- Using OpenAI models
- Need native Responses API features

**Choose DeepSeek provider (Codex-rs) when:**

- Cost is primary concern
- Web search is not needed
- Using DeepSeek's reasoning models

**Choose OpenCode with Exa when:**

- Web search across multiple providers
- Need code search capabilities
- Require fine-grained search control

---

## Future Considerations

### Codex-rs Limitations

1. **Provider dependency**: Web search limited to Responses API providers
2. **No code search**: Unlike OpenCode, no native code search implementation
3. **Feature flag complexity**: Multiple flags with precedence rules

### OpenCode Considerations

1. **External dependency**: Reliance on Exa AI service
2. **MCP protocol overhead**: Additional protocol layer
3. **Provider restrictions**: Some providers require flags

### Potential Improvements

1. **Unified web search abstraction** across both implementations
2. **Provider-independent web search** for Codex-rs
3. **Enhanced code search** in Codex-rs
4. **Standardized configuration** across both systems
