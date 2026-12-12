# conventions.md

## Naming
- Files: `kebab-case.ts` for multiword modules, `PascalCase.tsx` for React components.
- Types and interfaces: `PascalCase`. Functions and variables: `camelCase`.

## Error handling
- Return a `Result`-style type (`{ ok: true, value } | { ok: false, error }`) from handlers.
- Throw only for unrecoverable programming errors.

## Testing
- One test file per module, colocated: `orders.test.ts` next to `orders.ts`.
- Prefer integration tests at the boundary.

## Formatting
- 2-space indentation, single quotes, trailing commas where valid.
- `prettier` in CI; do not reformat files you are not otherwise changing.