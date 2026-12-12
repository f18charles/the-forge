# ARCHITECTURE.md — Orders Service

## Overview
A small orders service. HTTP API on top of a persistence layer, with handlers
that own business logic.

## Layers
- `api`      → HTTP routing and thin request handlers
- `handlers` → business logic (create / list / cancel orders)
- `db`       → persistence (schema + queries)

Import direction is `api → handlers → db`. `api` must not import `db` directly.

## Rules
- Handlers do not depend on the HTTP framework (no `req`/`res` types).
- `db` never imports from `handlers` or `api`.
- All DB access goes through functions in `handlers`; nothing else calls `db`.

## Decisions log
- 2025-01: Chose handlers layer over a service object to keep the call sites flat.
  Revisit if logic grows past ~300 lines per module.