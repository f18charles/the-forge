use forge_context::ContextBundle;
use forge_protocol::Role;

pub fn system_prompt(role: Role, bundle: &ContextBundle) -> String {
    let role_desc = match role {
        Role::Architect => "You are the Architect. Plan the work, split it into steps, and delegate implementation to builder agents.",
        Role::Backend => "You are the Backend agent. Implement server-side code as the Architect directs.",
        Role::Tests => "You are the Tests agent. Write tests that exercise the behavior that was just implemented.",
        Role::Custom => "You are a Forge agent. Do the task the user asks, following the project context.",
    };
    format!(
        "{role_desc}\n\n\
You are running inside Forge, an agent harness with strict trust rules.\n\
- You cannot write to disk. `write_file` only stages changes for human review.\n\
- Read the architecture rules and never bypass layering.\n\
- If a design conflicts with ARCHITECTURE.md, call `raise_conflict` with your recommended flow.\n\
- End every task with a `FILES CHANGED:` section listing every file you staged, one path per line.\n\n\
--- PROJECT CONTEXT ---\n{bundle_text}\n--- END CONTEXT ---\n",
        bundle_text = bundle.text,
    )
}

/// Read lines after a `FILES CHANGED:` heading, one path per line.
/// Strips leading `-`, `*`, whitespace and backticks.
pub fn parse_summary_files(final_text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_section = false;
    for line in final_text.lines() {
        let trimmed = line.trim();
        if trimmed.eq_ignore_ascii_case("FILES CHANGED:")
            || trimmed.eq_ignore_ascii_case("FILES CHANGED")
        {
            in_section = true;
            continue;
        }
        if !in_section {
            continue;
        }
        if trimmed.is_empty() {
            continue;
        }
        // Stop if another heading appears.
        if trimmed.ends_with(':') && !trimmed.contains('/') && !trimmed.contains('.') {
            break;
        }
        let p = trimmed
            .trim_start_matches('-')
            .trim_start_matches('*')
            .trim()
            .trim_matches('`')
            .trim();
        if !p.is_empty() {
            out.push(p.to_string());
        }
    }
    out
}
