# skills.md — Project skills

Edit this file to describe the skills agents should bring to this project.
The Forge agent reads it on every run.

## REST design
- Resource nouns, not verbs (`/orders`, not `/getOrders`).
- Proper status codes: 201 for create, 204 for delete, 4xx for client errors, 5xx for server errors.
- Idempotent PUT/DELETE.

## Testing
- Vitest for unit tests. One test file per module, colocated.
- Prefer integration tests at the HTTP boundary over unit-testing private functions.

## (Add your project-specific skills below)