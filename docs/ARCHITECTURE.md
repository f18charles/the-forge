# Forge architecture

## Crate graph

`forge-protocol` is the shared contract and has no dependencies on other crates.

```
forge-protocol  <- every other crate

forge-overlay   \
forge-audit      \
forge-context     >  forge-agents  ->  forge-core  ->  forge-desktop (apps/desktop/src-tauri)
forge-index      /
forge-term      /
```

- `forge-protocol` — pure data types, command argument structs, event payloads, `ForgeError`.
- `forge-overlay` — staging area for agent edits, SHA-256 hashing, path safety, diffs, and the
  accept/reject state machine. `Overlay::accept` is the only function that writes agent content
  to disk.
- `forge-audit` — append-only, hash-chained action log (`hash = sha256(prevHash + canonicalJson(entry))`).
- `forge-context` — loads the ordered context files and issues `ContextToken`, the type that
  unlocks agent tools.
- `forge-index` — tree-sitter import scanning, `.forge/rules.toml` layer rules, architecture
  graph, and conflict detection for staged content.
- `forge-term` — PTY terminals and one-shot commands, with error and port detection.
- `forge-agents` — LLM providers, tools, session store, budget, and the agent loop.
- `forge-core` — the façade the app talks to: project state, settings, events, git, file watching.
- `forge-desktop` — the Tauri shell. It translates commands and events and holds no business logic.

Library crates never depend on Tauri.

## Data flow of one agent change

1. **Propose.** The agent calls `write_file`. The tool stages the content in the overlay; the disk
   is untouched.
2. **Check.** The staged content is parsed and checked against `.forge/rules.toml`. A violation
   raises a `Conflict`, the session moves to `waitingForUser`, and the loop suspends until the user
   resolves the conflict.
3. **Review.** Every staged file appears in the pending list with its diff and proposed hash. The
   user can edit the staged content, which invalidates the old hash.
4. **Accept.** The UI sends `acceptFile` with the hash it displayed. `Overlay::accept` compares the
   hash and the current disk hash. A mismatch fails with `hashMismatch`, marks the file stale, and
   the UI re-fetches the diff.
5. **Write.** Only a matching hash is written, atomically, and the action is appended to the audit
   log.

## Trust rules

1. No agent tool can exist without a `ContextToken`, which only the gate can issue after every
   enabled context file is loaded in order.
2. Agents never write to disk; they stage into the overlay.
3. Only `Overlay::accept` writes agent content, and only against the reviewed hash.
4. Every staged file is listed for review; files missing from the agent's summary are flagged.
5. Architecture violations suspend the loop until the user decides.
6. Protected paths and shell commands require explicit approval.
7. Every tool call, staging, accept, reject, and conflict decision is appended to the hash chain.
8. The API key lives in the OS keychain and never appears in settings files, logs, events, or the
   audit log.
