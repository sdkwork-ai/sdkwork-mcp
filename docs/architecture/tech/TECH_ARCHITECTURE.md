# SDKWork MCP Technical Architecture

Status: active
Owner: mcp-platform
Updated: 2026-06-29
Specs: `../sdkwork-specs/DATABASE_FRAMEWORK_SPEC.md`, `../sdkwork-specs/WEB_FRAMEWORK_SPEC.md`

## 1. Architecture Overview

SDKWork MCP is an application-root service that exposes MCP registry and capability APIs through the SDKWork web gateway assembly. Persistence uses PostgreSQL with contract-first `database/` assets governed by `sdkwork-database` lifecycle SPI.

```text
Clients (PC/H5/Flutter)
  -> platform.api-gateway / application.public-ingress
  -> sdkwork-api-mcp-assembly
      -> sdkwork-routes-mcp-app-api (read)
      -> sdkwork-routes-mcp-backend-api (admin)
      ^ shared: sdkwork-routes-mcp-shared (service_ops, SdkWorkApiResponse envelope, record builders)
  -> sdkwork-intelligence-mcp-service
  -> sdkwork-intelligence-mcp-repository-sqlx
  -> PostgreSQL (ai_mcp_* tables)
```

## 2. Technology Choices

- Rust workspace crates for API, service, repository, and contracts
- `sqlx` PostgreSQL repository implementation
- `sdkwork-id-core` Snowflake IDs and UUID v4 for runtime entity creation
- JSONB columns for schema/config payloads; BOOLEAN for feature flags
- OpenAPI materialized from `tools/mcp_openapi_materialize.mjs`

## 3. System Boundaries And Modules

| Crate | Role |
| --- | --- |
| `sdkwork-mcp-contract` | Domain records and enums |
| `sdkwork-intelligence-mcp-service` | Validation and orchestration |
| `sdkwork-intelligence-mcp-repository-sqlx` | SQL persistence |
| `sdkwork-routes-mcp-shared` | Shared service operations, `SdkWorkApiResponse` / `ProblemDetail` mapping, record builders, tenant resolution |
| `sdkwork-routes-mcp-app-api` / `sdkwork-routes-mcp-backend-api` | HTTP route surfaces |
| `sdkwork-mcp-database-host` | Database module SPI registration |

Cross-cutting integrations:

- IAM tenant context via web request context headers
- File icons via `sdkwork-drive` URI validation (`drive://spaces/.../nodes/...`) in `validation.rs` using `sdkwork-drive-contract`
- Icon uploads are client-side through `@sdkwork/drive-app-sdk` on PC admin only; H5 and Flutter mobile are browse-only until admin/upload surfaces and generated drive mobile SDKs exist

## 4. Database Design

Contract version **1.2.0** — see `database/ddl/baseline/postgres/0001_mcp_baseline.sql`.

Active tables (10):

1. `ai_mcp_server_category` — dictionary (platform `tenant_id=0` + tenant overrides)
2. `ai_mcp_server` — registry metadata (`lifecycle_status`, `data_scope`, `uuid`)
3. `ai_mcp_connector` — `publish_status` + `lifecycle_status`, JSONB config
4. `ai_mcp_tool` / `ai_mcp_resource` / `ai_mcp_prompt` — capability catalogs
5. `ai_mcp_invocation_log` — append-only audit with `idempotency_key`
6. `ai_mcp_catalog_entry` / `ai_mcp_catalog_server` / `ai_mcp_catalog_prompt` — curated marketplace connector catalog: one entry (presentation, `auth_json`, `prompt_variables_json`, `published`), its server mounts (`transport` `streamable-http` or `stdio` with `command_ref`/`args_json`, `oauth_*`, credential bindings) and its guided prompts

Planned tables (registry only, no DDL yet):

- `ai_mcp_server_binding`
- `ai_mcp_tool_approval`
- `ai_mcp_capability_sync_job`

## 5. API, SDK, And Data Ownership

- API authority: `sdkwork-mcp.backend`, `sdkwork-mcp.app`
- HTTP success bodies use `SdkWorkApiResponse` (`code`, `data`, `traceId`); lists use `data.items` + `data.pageInfo`; singles use `data.item`
- List routes accept `SdkWorkListQuery` (`page`, `page_size`, `q`); default `page_size=20`, max `200`; invocation lists support DB-backed offset pagination with optional `server_id` filter
- Marketplace connector catalog: `GET /app/v3/api/mcp/catalog/entries` returns published `ai_mcp_catalog_entry` rows ordered by `sort_order, entry_key` (optional `category_code` filter; a `TENANT` login reads only tenant-global `organization_id=0` rows, while an `ORGANIZATION` login reads its own organization rows plus tenant-global rows whose `entry_key` no live published organization row shadows), each entry nested with its `servers` and `prompts` so the market renders from one request; `GET /app/v3/api/mcp/catalog/entries/{entryKey}` returns one published entry (`data.item`, organization tier first, then the declared tenant-global fallback) and `404` for a key the caller's scope does not hold
- Errors use `application/problem+json` (`ProblemDetail`) via `sdkwork-web-core`
- Generated SDKs: `sdks/sdkwork-mcp-backend-sdk`, `sdks/sdkwork-mcp-app-sdk` (TypeScript + Flutter)
- Breaking field rename in v1.1.0: entity `status` -> `lifecycle_status`; connector publish state -> `publish_status`

## 6. Security, Privacy, And Observability

- Multi-tenant queries always filter `tenant_id` (categories include shared `tenant_id=0`)
- Secrets stored as `secret_ref`, never in `args_json` or invocation payloads at rest without redaction policy
- Invocation log supports `request_id`, `trace_id`, `idempotency_key`
- Backend `POST /backend/v3/api/mcp/invocations` appends audit rows with idempotent replay when `idempotency_key` is supplied
- Health endpoints: `/livez`, `/readyz`, `/healthz` on both API surfaces

## 7. Deployment And Runtime Topology

See `specs/topology.spec.json` for standalone vs cloud profiles. Database identity resolves exclusively through `SDKWORK_DATABASE_*`.

PC client (`apps/sdkwork-mcp-pc`):

- Package directories: `packages/sdkwork-mcp-pc-{core,commons,hub,console,admin,admin-core,shell}`
- npm scopes: `@sdkwork/mcp-pc-*`
- Marketplace: `/mcp-hub` (category filters, server cards, capability tabs)
- Tenant console: `/console/mcp`
- Admin: `/admin/servers`, `/admin/categories`, `/admin/invocations`
- Server detail tabs: Connectors | Capabilities | Settings (`updateAdminServer` for lifecycle, visibility, metadata)
- UI flow: pages → `@sdkwork/mcp-pc-core` services → generated MCP SDKs (no raw HTTP)
- Permissions: `specs/mcp-admin.permissions.json` → `@sdkwork/mcp-pc-admin-core`

H5 client (`apps/sdkwork-mcp-h5`):

- Package directories: `packages/sdkwork-mcp-h5-{core,commons,mcp,shell}`
- npm scopes: `@sdkwork/mcp-h5-*`
- SDK entry: `@sdkwork/mcp-h5-core` → `mcpAppSdkClient` → generated `sdkwork-mcp-app-sdk`
- Feature modules: `@sdkwork/mcp-h5-mcp`

Flutter client (`apps/sdkwork-mcp-flutter-mobile`):

- Dart package: `packages/sdkwork_mcp_flutter_mobile_core`
- Generated client: `sdks/sdkwork-mcp-app-sdk/sdkwork-mcp-app-sdk-flutter`
- Routes: marketplace list and server detail via `McpRoutes`
- SDK entry: `sdk_clients.dart` → generated MCP app SDK (no raw HTTP)

## 8. Verification

```bash
pnpm db:validate
cargo test --workspace
pnpm api:materialize
pnpm verify
```

## 9. Architecture Decision Index

- ADR-DB-001: Contract-first `ai_mcp_*` module prefix under `ai` intelligence domain
- ADR-DB-002: Application-assigned Snowflake primary keys (no BIGSERIAL)
- ADR-API-001: Separate app read and backend admin route crates
