# Using DeepSeek with Codex

DeepSeek is a built-in provider in Codex that offers high-quality AI models compatible with the OpenAI API format.

## Getting a DeepSeek API Key

1. Visit [DeepSeek Platform](https://platform.deepseek.com/api_keys)
2. Sign up or log in to your DeepSeek account
3. Generate a new API key
4. Copy your API key (it will start with `sk-`)

## Configuration

Add DeepSeek configuration to your `~/.codex/config.toml`:

**Option 1: Just set the API key (built-in provider)**
```toml
# DeepSeek is built-in, so you can just configure the API key
deepseek_api_key = "sk-your-deepseek-api-key-here"
```

**Option 2: Configure via experimental_bearer_token**
```toml
[model_providers.deepseek]
name = "DeepSeek"
experimental_bearer_token = "sk-your-deepseek-api-key-here"
```

**Option 3: Use environment variable for better security**
```toml
[model_providers.deepseek]
name = "DeepSeek"
env_key = "DEEPSEEK_API_KEY"
```

Then set the environment variable:
```bash
export DEEPSEEK_API_KEY="sk-your-deepseek-api-key-here"
```

> **Note**: When you add a `[model_providers.deepseek]` section, you must include `name = "DeepSeek"` because you're overriding the built-in provider definition.

## Using DeepSeek

Run Codex with DeepSeek as the provider:

```bash
codex -c model_provider=deepseek
```

Or select DeepSeek from the provider menu when starting Codex:

```bash
codex
# Then select "DeepSeek" from the provider menu
```

You can also set it as the default in your `config.toml`:

```toml
model_provider = "deepseek"

[model_providers.deepseek]
name = "DeepSeek"
experimental_bearer_token = "sk-your-api-key"
```

Then just run `codex` without any flags.

## Available Models

DeepSeek offers two main models:

- **deepseek-chat** (DeepSeek-V3.2): General purpose model with tool calling support
- **deepseek-reasoner** (DeepSeek-R1): Reasoning-focused model (does NOT support tool calling)

By default, `deepseek-chat` is used as it supports all Codex features including tool calling.

## Important Notes

### Tool Calling Support

- ✅ **deepseek-chat**: Full tool calling support (default)
- ❌ **deepseek-reasoner**: Does NOT support tool calling

If you need to use tools with Codex (file operations, command execution, etc.), use `deepseek-chat`.

### API Compatibility

DeepSeek uses the Chat Completions API format, making it fully compatible with OpenAI's API structure. However, it uses a different wire protocol than OpenAI's Responses API.

## Customizing Base URL

If needed, you can override the default base URL:

```toml
[model_providers.deepseek]
name = "DeepSeek"
base_url = "https://api.deepseek.com"
experimental_bearer_token = "sk-your-api-key"
```

## Pricing

DeepSeek offers competitive pricing. Visit [DeepSeek Pricing](https://api-docs.deepseek.com/quick_start/pricing) for current rates.

## Support

For DeepSeek-specific issues:
- [DeepSeek API Documentation](https://api-docs.deepseek.com/)
- [DeepSeek Discord](https://discord.gg/Tc7c45Zzu5)

For Codex integration issues, please file an issue on the [Codex GitHub repository](https://github.com/openai/codex/issues).
