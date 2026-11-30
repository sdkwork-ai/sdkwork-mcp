# apis

OpenAPI authorities for **sdkwork-mcp**. Materialized from route crates via `pnpm api:materialize`.

| Authority | Path | Surface |
|-----------|------|---------|
| App (read) | `app-api/mcp/mcp-app-api.openapi.json` | `/app/v3/api/mcp/*` |
| Backend (admin) | `backend-api/mcp/mcp-backend-api.openapi.json` | `/backend/v3/api/mcp/*` |

## Backend routes (P1)

| Method | Path | Operation |
|--------|------|-----------|
| GET/POST | `/backend/v3/api/mcp/categories` | list / upsert (create-or-update) categories |
| GET/PATCH/DELETE | `/backend/v3/api/mcp/categories/{categoryCode}` | retrieve / partial update / soft-delete one category |
| POST | `/backend/v3/api/mcp/categories/{categoryCode}/move` | move one category up/down among its siblings |
| GET/POST/PUT/DELETE | `/backend/v3/api/mcp/servers` | server CRUD |
| GET/POST/DELETE | `/backend/v3/api/mcp/servers/{serverId}/connectors` | connector management |
| POST | `/backend/v3/api/mcp/servers/{serverId}/tools` | upsert tool |
| POST | `/backend/v3/api/mcp/servers/{serverId}/resources` | upsert resource |
| POST | `/backend/v3/api/mcp/servers/{serverId}/prompts` | upsert prompt |
| GET | `/backend/v3/api/mcp/invocations` | list invocation audit |
| POST | `/backend/v3/api/mcp/invocations` | append invocation (idempotent via `idempotency_key`) |
| GET | `/backend/v3/api/mcp/featured_shelves` | list curated shelves (`?scope=mcp`) |
| PUT | `/backend/v3/api/mcp/featured_shelves/{scope}/{shelfCode}` | place/replace one shelf and its whole member set |
| DELETE | `/backend/v3/api/mcp/featured_shelves/{scope}/{shelfCode}` | remove one shelf and its members (`204`) |

## App routes (P1)

Read-only: categories, servers, tools, resources, prompts, invocations, and the
curated MCP shelves at `GET /app/v3/api/mcp/featured_shelves?scope=mcp`.

All list routes accept `SdkWorkListQuery` query parameters: `page` (default 1), `page_size` (default 20, max 200), `q` (free-text filter). Invocation lists also accept optional `server_id`. Success responses use `data.items` + `data.pageInfo` per `API_SPEC.md` section 14.1.

## Regenerate

```bash
pnpm api:materialize
pnpm api:check
```
