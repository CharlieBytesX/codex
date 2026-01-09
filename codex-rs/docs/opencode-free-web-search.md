# OpenCode Free Web Search: How It Works

## Overview

OpenCode provides web search capabilities to users at **zero cost** through a strategic partnership with **Exa AI**. This document explains the business model, technical implementation, and strategic reasoning behind this "free" offering.

---

## The Secret: Exa's Public MCP Server

### No API Key Required

OpenCode connects directly to Exa's public Model Context Protocol (MCP) server without any authentication:

```typescript
// File: opencode/packages/opencode/src/tool/websearch.ts

const API_CONFIG = {
  BASE_URL: "https://mcp.exa.ai", // Public endpoint, no auth required
  ENDPOINTS: {
    SEARCH: "/mcp",
  },
  DEFAULT_NUM_RESULTS: 8,
};
```

**No authentication headers are sent:**

```typescript
const headers: Record<string, string> = {
  "accept": "application/json, text/event-stream",
  "content-type": "application/json",
};
// No Authorization or API key headers!
```

### Direct JSON-RPC 2.0 Calls

The implementation makes simple JSON-RPC 2.0 requests:

```typescript
const searchRequest: McpSearchRequest = {
  jsonrpc: "2.0",
  id: 1,
  method: "tools/call",
  params: {
    name: "web_search_exa",
    arguments: {
      query: params.query,
      type: params.type || "auto",
      numResults: params.numResults || 8,
      livecrawl: params.livecrawl || "fallback",
      contextMaxCharacters: params.contextMaxCharacters,
    },
  },
};

const response = await fetch(
  `${API_CONFIG.BASE_URL}${API_CONFIG.ENDPOINTS.SEARCH}`,
  {
    method: "POST",
    headers,
    body: JSON.stringify(searchRequest),
  },
);
```

### Public by Design

From Exa's official MCP server documentation:

```
Remote Exa MCP URL:
https://mcp.exa.ai/mcp

You can enable specific tool(s) using the `tools` parameter:
https://mcp.exa.ai/mcp?tools=web_search_exa,get_code_context_exa

Or enable all tools:
https://mcp.exa.ai/mcp?tools=web_search_exa,deep_search_exa,get_code_context_exa,...

You may include your exa api key in the url like this:
https://mcp.exa.ai/mcp?exaApiKey=YOUREXAKEY
```

**Key observation:** API key is optional. Exa's server accepts requests without it.

---

## Exa's Business Model: Freemium Strategy

### Pricing Structure (from exa.ai/pricing)

#### Pay-As-You-Go Plan

| Service         | Price                                     |
| --------------- | ----------------------------------------- |
| **Web Search**  | $5 per 1K requests (1-25 results)         |
|                 | $25 per 1K requests (26-100 results)      |
| **Deep Search** | $15 per 1K requests                       |
| **Contents**    | $1 per 1K pages (text/highlights/summary) |
| **Answer API**  | $5 per 1K answers                         |
| **Research**    | $5 per 1K tasks                           |

#### What's Free

```
For individuals and small teams. Get started with $10 in free credits.
No credit card required.
```

### The Freemium Hook

**Free Tier Includes:**

- ✅ Public MCP server access (no API key needed)
- ✅ Basic web search functionality
- ✅ Code search across GitHub, docs, StackOverflow
- ✅ Standard search modes: `auto`, `fast`, `deep`
- ✅ Configurable result counts (up to 25 by default)
- ✅ $10 free credits for API dashboard

**Paid Features:**

- Higher rate limits and QPS
- Up to 1,000 results per search
- Custom moderation settings
- Enterprise SLA and support
- Advanced tools: `deep_researcher`, `company_research`, `linkedin_search`
- Zero data retention options
- Custom datasets

---

## Why Exa Offers This For Free

### 1. Ecosystem Lock-In Strategy

**Goal:** Become the de facto search layer for AI agents

```
Exa's Positioning: "Exa is a search engine made for AIs"
```

By making web search free for AI tools like OpenCode, Exa:

- Builds widespread developer adoption
- Creates dependency on their search infrastructure
- Positions themselves as the standard for AI web search
- Competes with Google and Bing for the AI agent market

### 2. Market Capture Before Competitors

**The AI Search Race:**

- Google has web search but no AI-first API
- Bing has web search but no semantic AI capabilities
- OpenAI is building web search but not yet ecosystem-ready
- Exa moves first by offering free access

**Strategy:** Sacrifice short-term revenue for market dominance

### 3. Freemium Economics

**Marginal Cost Argument:**

- Search queries cost pennies (not dollars)
- Bandwidth costs continue to decrease
- Exa's infrastructure scales efficiently
- Customer acquisition cost is essentially zero

**Lifetime Value Calculation:**

```
Free User → Adopts Exa for AI → Builds Integration → Upgrades for Scale
```

### 4. Data Network Effects

**What Exa Gains:**

- Query patterns from thousands of AI agents
- Understanding of what developers search for
- Feedback on search quality and relevance
- Growing index of web content

**This data is valuable** for improving their AI search algorithms and training better models.

### 5. Competing with Giants

**Market Positioning:**

| Competitor | Approach              | Exa's Response        |
| ---------- | --------------------- | --------------------- |
| Google     | General search engine | AI-first, API-focused |
| Bing       | Microsoft integration | Open, free access     |
| SerpAPI    | Paid aggregation      | Direct, free MCP      |
| Tavily     | AI search API         | Broader tool set      |

**Exa's advantage:** First-mover in free AI search for agents

---

## What OpenCode Actually Gets Free

### ✅ Included in Free Tier

**Core Search Features:**

- `web_search_exa` - Real-time web search
- `get_code_context_exa` - Code search
- `crawling_exa` - URL content extraction

**Search Modes:**

- `auto` - Balanced search (default)
- `fast` - Quick results
- `deep` - Comprehensive search

**Parameters:**

- `numResults` - Configurable (default 8)
- `livecrawl` - Fallback or preferred live content
- `contextMaxCharacters` - LLM-optimized context (default 10,000)

**Timeout:**

- 25 seconds per request

### ❌ Not Included (Paid Features)

**Advanced Tools:**

- `deep_search_exa` - Enhanced search with summaries
- `company_research_exa` - Business intelligence
- `linkedin_search_exa` - LinkedIn data
- `deep_researcher_start/check` - AI research agents

**Enterprise Features:**

- Rate limits beyond free tier
- QPS (queries per second) customization
- Custom moderation settings
- SLA guarantees
- Zero data retention

---

## Technical Implementation Details

### Architecture

```
User Request
    ↓
OpenCode Tool Layer
    ↓
JSON-RPC 2.0 Request
    ↓
HTTPS POST to https://mcp.exa.ai/mcp
    ↓
Exa MCP Server (Free Tier)
    ↓
SSE Response
    ↓
Parsed Results
```

### Request Format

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

### Response Format

```json
{
  "jsonrpc": "2.0",
  "result": {
    "content": [
      {
        "type": "text",
        "text": "search results content..."
      }
    ]
  }
}
```

### Code Search Variant

OpenCode also provides free code search:

```typescript
// File: opencode/packages/opencode/src/tool/codesearch.ts

const API_CONFIG = {
  BASE_URL: "https://mcp.exa.ai", // Same free endpoint
  ENDPOINTS: {
    SEARCH: "/mcp",
  },
};

// Calls: get_code_context_exa
// Query examples:
// - "React useState hook examples"
// - "Python pandas dataframe filtering"
// - "Express.js middleware"
// - "Next js partial prerendering configuration"
```

### Timeout Configuration

```typescript
const controller = new AbortController();
const timeoutId = setTimeout(() => controller.abort(), 25000);

// 25-second timeout for search requests
```

---

## Comparison: OpenCode vs Codex-rs

### Cost Structure

| Aspect               | OpenCode             | Codex-rs                          |
| -------------------- | -------------------- | --------------------------------- |
| **Web Search Cost**  | Free (Exa sponsored) | Included with OpenAI subscription |
| **Code Search**      | Free (Exa)           | Not implemented                   |
| **Provider Support** | 75+ LLM providers    | Limited by Responses API          |
| **Authentication**   | None required        | OpenAI OAuth required             |
| **Total Users**      | Thousands via Exa    | OpenAI subscribers                |

### Technical Comparison

| Feature          | OpenCode              | Codex-rs                         |
| ---------------- | --------------------- | -------------------------------- |
| **Source**       | Exa AI (external)     | OpenAI (native)                  |
| **Protocol**     | JSON-RPC 2.0 over MCP | OpenAI Responses API             |
| **Caching**      | Via `livecrawl` param | Via `external_web_access: false` |
| **Search Types** | auto/fast/deep        | Single mode                      |
| **Code Search**  | ✅ Free               | ❌ Not available                 |
| **Result Count** | Configurable          | Fixed by API                     |

### Strategic Positioning

**OpenCode Approach:**

- Partner with Exa for free search
- Support all 75+ LLM providers
- Provide code search as bonus
- Zero infrastructure cost

**Codex-rs Approach:**

- Rely on OpenAI's native web search
- Limited to OpenAI models only
- No code search capability
- Dependent on OpenAI's pricing

---

## Business Analysis

### Why This Works for Exa

**Benefits:**

1. Massive user acquisition (thousands of OpenCode users)
2. Developer ecosystem lock-in
3. Data collection on AI agent search patterns
4. Brand positioning as "AI search engine"
5. Competitive moat against Google/Bing

**Costs:**

1. Server infrastructure for free tier
2. Bandwidth for search requests
3. Index maintenance
4. Support for free users

**ROI Calculation:**

```
Cost: $X per month (servers + bandwidth)
Benefit: Y developers using Exa
         Z AI agents querying Exa
         Market share in AI search

Verdict: Worth it for market capture
```

### Why This Works for OpenCode

**Benefits:**

1. Professional web search at zero cost
2. Code search as differentiating feature
3. Support for 75+ providers (not just OpenAI)
4. No infrastructure to maintain
5. Fast time-to-market

**Risks:**

1. Dependency on Exa's free tier
2. No SLA guarantee
3. Potential rate limiting
4. Exa could change terms
5. Vendor lock-in

**Mitigations:**

- Can add other search providers
- Monitor Exa's business decisions
- Fallback to OpenAI for critical features

---

## Strategic Implications

### For the AI Tool Market

This demonstrates a broader trend:

```
Traditional Model: Pay-per-search
New Model: Free to build ecosystem, monetize later

Examples:
- Stripe: Free during development, pay at scale
- AWS: Free tier for 12 months
- Exa: Free MCP for AI agents
- OpenAI: Free tier for ChatGPT users
```

### For OpenCode's Value Proposition

**Competitive Advantage:**

- Provides web search "for free" to users
- Supports non-OpenAI providers with search
- Offers code search (unique feature)
- Zero infrastructure cost

**Differentiation:**

- Codex-rs: OpenAI-only web search
- OpenCode: Multi-provider web search
- Gap: $10-25/month savings per user

### For Exa's Growth

**Metrics (from GitHub):**

- 3.5k stars on exa-mcp-server
- 270 forks
- 5.3M+ calls via Smithery
- Growing adoption in AI community

**Positioning:**

- "Search engine made for AIs"
- First-mover in free AI search API
- Competing with Google/Bing for AI agents

---

## Limitations and Considerations

### Rate Limits

While Exa doesn't publicly disclose free tier limits, expect:

- QPS (queries per second) throttling
- Daily request quotas
- Result count restrictions

### Terms of Service

**Potential Restrictions:**

- No commercial use (unlikely, but possible)
- Attribution requirements
- Prohibited use cases
- Data retention policies

### Long-Term Sustainability

**Questions:**

- How long will Exa keep the free tier?
- What happens if Exa raises prices?
- Can Exa sustain free access at scale?
- Will competitors offer similar deals?

**Observations:**

- Exa raised $35M+ in funding (Series B)
- Big tech backing for ecosystem play
- Similar to how GitHub免费 hosted CI/CD

---

## Alternatives Considered

### Other Free Web Search Options

| Service                        | Cost        | Features          | Limitations   |
| ------------------------------ | ----------- | ----------------- | ------------- |
| **Exa (MCP)**                  | Free        | Web + Code search | Rate limited  |
| **DuckDuckGo**                 | Free        | Basic search      | No API        |
| **Brave Search**               | Free        | Basic search      | No free API   |
| **SerpAPI**                    | $50+/month  | Full API          | Paid only     |
| **Bing API**                   | Pay-per-use | Full API          | Expensive     |
| **Google Programmable Search** | Pay-per-use | Full API          | Complex setup |

**Exa wins** because:

- MCP protocol is AI-agent native
- Code search included
- Free and easy to integrate
- Developer-friendly documentation

---

## Future Outlook

### Possible Scenarios

**Scenario 1: Exa Keeps Free Tier**

- OpenCode continues benefiting
- Ecosystem grows
- Win-win for both

**Scenario 2: Exa Adds Restrictions**

- Rate limits decrease
- Feature access reduced
- OpenCode needs fallback

**Scenario 3: Exa Removes Free Tier**

- All users need API keys
- OpenCode must adapt
- Potential vendor lock-in

**Scenario 4: Competition Emerges**

- Google/Bing offer free AI search
- OpenAI builds native web search
- Exa forced to maintain free tier

### Recommendations

**For OpenCode Users:**

1. Enjoy free web search while available
2. Consider Exa API key for production
3. Monitor Exa's business decisions

**For OpenCode Developers:**

1. Keep search abstraction layer flexible
2. Consider adding backup providers
3. Document dependency on Exa
4. Plan for potential changes

**For Exa:**

1. Maintain free tier for ecosystem growth
2. Provide clear upgrade path
3. Communicate any policy changes
4. Consider enterprise features for revenue

---

## Conclusion

OpenCode provides **free web search** through Exa AI's strategic **freemium MCP server**. This is not a bug or oversight—it's a deliberate business strategy by Exa to capture the AI search market before competitors.

### Key Takeaways

1. **Free Access:** Exa's public MCP server requires no API key
2. **Business Model:** Freemium - free to build ecosystem, monetize at scale
3. **Strategic Value:** Market capture before Google/Bing react
4. **Technical Quality:** Professional-grade search, not a free-tier hack
5. **Risk:** Dependency on Exa's continued generosity

### The Bigger Picture

This represents a shift in how AI tools are monetized:

```
Old Model: Pay-per-use from day one
New Model: Free to build ecosystem, charge at scale

Winner takes all in AI infrastructure
Exa is betting big on this strategy
```

OpenCode benefits from this trend, providing users with professional web search at zero cost—making AI agent tools more accessible and powerful for everyone.

---

## References

- **Exa MCP Server:** https://github.com/exa-labs/exa-mcp-server
- **Exa Documentation:** https://docs.exa.ai/
- **Exa Pricing:** https://exa.ai/pricing
- **MCP Protocol:** https://modelcontextprotocol.io/
- **OpenCode Web Search Implementation:** `opencode/packages/opencode/src/tool/websearch.ts`
- **OpenCode Code Search Implementation:** `opencode/packages/opencode/src/tool/codesearch.ts`
