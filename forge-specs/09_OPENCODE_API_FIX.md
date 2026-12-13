# 09 — opencode prompt: fix the API connection (urgent) + quick UI fixes

Branch: create `fix/provider-layer` from `main`. One commit per step. Before each commit: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `pnpm --filter desktop build:ui`, UI tests. Do not change trust rules. If you change the protocol, update `crates/forge-protocol`, `apps/desktop/src/types/protocol.ts`, `docs/PROTOCOL.md` and the mock bridge together.

Symptom: with a valid DeepSeek key, sessions fail. Review of the code found the causes below. Verify DeepSeek facts against https://api-docs.deepseek.com (model IDs and thinking mode) before coding, because DeepSeek has renamed models before.

---

## Verified defects

1. **Invalid model ID.** `crates/forge-protocol/src/types.rs:6` defaults the Architect model to `deepseek-pro`. DeepSeek's accepted IDs are `deepseek-flash` and `deepseek-v4-pro`. Architect sessions fail on the first request. The same wrong ID is in `crates/forge-agents/src/budget.rs` (price table), `TopBar.tsx`, `SettingsPage.tsx` (datalist), `useAppStore.ts`, and `bridge/mockData.ts`.
2. **Wrong message format on the wire.** `providers/openai_compat.rs` sends `req.messages` serialized straight from the internal `ChatMessage` (`{role, content, tool_calls:[{id,name,args}], tool_call_id}`). OpenAI-compatible APIs require assistant tool calls as `{id, type:"function", function:{name, arguments:"<JSON string>"}}`, tool results as `{role:"tool", tool_call_id, content}`, and no empty `tool_calls` array on other roles. Every request after the first tool call is malformed.
3. **Thinking-mode contract not implemented.** DeepSeek enables thinking by default, and when `tools` are sent the previous `reasoning_content` must be passed back or the API returns 400. The stream parser ignores `delta.reasoning_content` and `ChatMessage` has no field for it.
4. **No resilience:** `reqwest::Client::new()` has no timeouts; no retry on 429/5xx/network errors; SSE parser assumes `\n` line ends and flushes only one pending tool call per finish; no usage fallback when the provider omits `usage`.
5. **Provider list is a closed enum** (`Deepseek | Anthropic | Openai | Ollama`), so other OpenAI-compatible services cannot be added, and there is no model list or connection test.
6. Errors are mapped to `ForgeError::provider` but the UI gives no actionable guidance.

---

## Step 1 — model IDs and migration
- Defaults: architect `deepseek-v4-pro`, builder `deepseek-flash`. Update all files listed in defect 1 and the price table keys (`deepseek-flash`, `deepseek-v4-pro`).
- Settings migration on load: `deepseek-pro` → `deepseek-v4-pro`; legacy `deepseek-chat` / `deepseek-reasoner` → `deepseek-flash`. Test it with an old settings JSON.

## Step 2 — correct wire format
- Keep the internal `ChatMessage`, but add a function `to_openai_messages(&[ChatMessage]) -> Vec<serde_json::Value>` that produces exact OpenAI format (assistant: `content` may be null when `tool_calls` present; tool: `role:"tool"`; omit empty arrays and null fields). Use it in the request body.
- Same for Anthropic: `to_anthropic_messages` (system extracted to top-level, `tool_use` and `tool_result` blocks). Add golden-JSON tests for both.

## Step 3 — thinking / reasoning support
- Add `reasoning_content: Option<String>` to `ChatMessage` (serde default, persisted in the store, schema migration if needed).
- Parse `delta.reasoning_content` into `StreamChunk::Reasoning(String)`. The runner accumulates it into the assistant message and **sends it back** on every later request that carries tools (OpenAI-compat providers that supply it).
- New setting `reasoning`: `"off" | "low" | "high" | "max"` (default `"off"` for builder, `"high"` for architect; per-role), sent as `{"thinking":{"type":"disabled"}}` or `reasoning_effort` as per the DeepSeek docs, and ignored by providers that do not support it.
- UI: show reasoning as a collapsed "Thinking…" block in the transcript (new `TranscriptItem` variant `reasoning`, collapsed by default). Count reasoning tokens in cost.

## Step 4 — provider registry instead of an enum
- Protocol: replace `provider: Provider` with `provider: string` (id) plus `providers: ProviderConfig[]` in `Settings`:
  `ProviderConfig { id, name, kind: "openai" | "anthropic", baseUrl, headers: Record<string,string>, models: ModelInfo[], apiKeySet }` and `ModelInfo { id, name, contextWindow: number|null, supportsTools: bool, supportsReasoning: bool }`.
- Built-in presets (data, not code): DeepSeek `https://api.deepseek.com`, OpenAI `https://api.openai.com/v1`, Anthropic `https://api.anthropic.com`, Google Gemini (OpenAI-compatible) `https://generativelanguage.googleapis.com/v1beta/openai`, OpenRouter `https://openrouter.ai/api/v1`, Groq `https://api.groq.com/openai/v1`, Mistral `https://api.mistral.ai/v1`, xAI `https://api.x.ai/v1`, Together `https://api.together.xyz/v1`, Ollama `http://localhost:11434/v1`, LM Studio `http://localhost:1234/v1`. Verify each URL against the vendor docs before shipping.
- **Custom provider**: name + base URL + API key + optional extra headers, kind `openai`.
- API keys stored per provider in the OS keychain (`api-key:<providerId>`).
- Settings UI: provider list with add/edit/remove, per-provider key field, model list with **Refresh models** (`GET {baseUrl}/models`; Anthropic `GET /v1/models`), manual model entry fallback.
- Per-role model choice stores `providerId + modelId`; the top-bar model picker lists models of configured providers.

## Step 5 — connection test and clear errors
- New command `testProvider { providerId, modelId }` → `{ ok, latencyMs, error?: { kind, message, hint } }`. It sends a tiny request (`max_tokens` ≤ 16). Error kinds: `auth` (401/403), `modelNotFound` (404 or 400 naming the model), `rateLimit` (429), `network`, `tls`, `timeout`, `badRequest`, `server`. Each has a human hint ("Check the model ID: DeepSeek accepts deepseek-flash and deepseek-v4-pro").
- Settings shows a **Test connection** button with the result. A failing run puts the same classified error in the transcript and the Errors panel (with an "Open settings" link). Never log keys or full bodies.

## Step 6 — resilience
- reqwest client: connect timeout 10 s, idle read timeout 60 s on streams, total timeout only for non-streaming calls; `Accept: text/event-stream`; rustls.
- Retry up to 3 times with exponential backoff and jitter on network errors, 429 and 5xx; honor `Retry-After`; never retry 4xx other than 429; abort promptly when the session is cancelled.
- SSE parser: accept `\r\n`, `data:` with or without a space, ignore `:` comment lines, handle events split across chunks, flush **all** pending tool calls at finish, treat `finish_reason: "length"` as an error with a hint, support `[DONE]`.
- If `usage` is missing, estimate from text length and mark the cost as estimated.

## Step 7 — tests against a local mock server
Add integration tests (use `wiremock` or a tiny `axum` server) that emulate DeepSeek: (a) returns 400 if `reasoning_content` is missing on a follow-up request with tools (prove Step 3), (b) 401, (c) 404 unknown model, (d) 429 with `Retry-After` then success, (e) malformed/split SSE, (f) two parallel tool calls in one response, (g) provider omitting `usage`. Plus one test that a full runner loop (tool call → tool result → final answer) works against the mock for both `openai` and `anthropic` kinds.

## Step 8 — optional live check (needs a real key, $1 budget)
Add an `#[ignore]` test or a documented script that runs one tiny task against the real DeepSeek API with `deepseek-flash`, once with `reasoning: off` and once with `high`. Record results in `docs/INTEGRATION_NOTES.md`.

---

# Quick UI fixes (separate commit, ~30 minutes)

1. **"Webby" overscroll and rubber-banding:** in `index.css` set `html, body, #root { height:100%; overflow:hidden; overscroll-behavior:none; }` and on every scroll container `overscroll-behavior: contain`. Only inner panels scroll.
2. Make the chrome feel native: `user-select:none` on menus, tabs, sidebars, status bar (keep selectable in editor, transcript, terminal, inputs); `-webkit-user-drag:none` on images/links; disable the browser context menu except in inputs/editors/terminal (use `onContextMenu` to preventDefault globally and render Forge's own menu where one exists); prevent pinch/ctrl+wheel page zoom; block F5 / Ctrl+R reload and Ctrl+P print in production builds (and WebView2 browser accelerator keys if the Tauri version exposes the option).
3. Show provider errors visibly: add a dismissible banner at the top of the Agents transcript for the active session when its last run failed, with the classified message and an "Open settings" button.

---

## Done when
Tests green; a real DeepSeek run with `deepseek-flash` completes a tool loop; `deepseek-v4-pro` works for the Architect; the Settings test button reports clear errors for a wrong key and a wrong model; adding a custom OpenAI-compatible provider (for example local Ollama) works without code changes; the overscroll issue is gone. Report the branch name, commit list, and the output of the live check.
