# Integration notes

## DeepSeek live check (spec 09, step 8)

Status: **not executed in this environment.** No real API key was available, and the
check spends money, so it is an ignored test that must be run on purpose.

How to run one tiny task against the real API (`deepseek-flash`), once with thinking
off and once with `high`:

```powershell
$env:DEEPSEEK_API_KEY = "sk-..."
cargo test -p forge-agents --test live_deepseek -- --ignored --nocapture
```

What it does:

- Sends one request with a `read_file` tool spec and `max_tokens = 32`.
- `live_deepseek_flash_without_reasoning` uses `{"thinking":{"type":"disabled"}}`.
- `live_deepseek_flash_with_high_reasoning` uses
  `{"thinking":{"type":"enabled"},"reasoning_effort":"high"}`.
- Prints the usage line, whether a `reasoning_content` chunk arrived, and the text.
- Fails if the model returns no text.

Verified facts (checked 2026-12-14 against api-docs.deepseek.com):

- Accepted model IDs: `deepseek-flash`, `deepseek-v4-pro`.
- Thinking mode is on by default; `{"thinking":{"type":"enabled|disabled"}}` toggles it,
  `reasoning_effort` accepts `low`, `high`, `max`.
- With the `tools` parameter present, every previous assistant `reasoning_content` must
  be sent back or follow-up requests fail with HTTP 400.

## Local mock coverage

`crates/forge-agents/tests/provider_mock.rs` emulates DeepSeek with `wiremock`:

- 400 when a tool follow-up drops `reasoning_content`, success when it is echoed.
- 401 (auth), 404 (unknown model), 429 + `Retry-After` then success (exactly one retry).
- Malformed and comment SSE lines, parallel tool calls, omitted usage.
- Full runner loop (tool call, tool result, final answer) for `openai` and `anthropic`
  kinds.
