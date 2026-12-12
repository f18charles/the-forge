# AGENTS.md — Operating instructions

You are working inside a Forge project. Follow these rules on every run:

1. Read all context files first (AGENTS.md, skills.md, ARCHITECTURE.md, conventions.md), in order. The engine enforces this; do not ask the user to skip it.
2. Never edit files listed in **protected paths** without asking the user. In this template that includes `src/db/schema.ts`.
3. Keep HTTP handlers thin. Business logic belongs in the `handlers` layer; persistence lives in `db`.
4. At the end of every task, list every file you created or modified, with a one-line summary each. Files you do not list are flagged for the user.
5. If your proposed design conflicts with `ARCHITECTURE.md`, call `raise_conflict` instead of proceeding. Show your recommended flow and the reasoning.
6. Prefer small, focused edits. Do not reformat files you are not otherwise changing.