# SDKWork MCP Database

Contract version: **1.2.0**  
Module: `mcp` | Prefix: `ai_mcp_` | Engine: PostgreSQL

## Layout

| Path | Purpose |
| --- | --- |
| `contract/schema.yaml` | Portable schema contract (L2) |
| `contract/table-registry.json` | Table ownership and lifecycle |
| `contract/prefix-registry.json` | `ai_mcp_` module prefix |
| `ddl/baseline/postgres/0001_mcp_baseline.sql` | Greenfield baseline DDL |
| `catalog/catalog.json` | Canonical connector marketplace catalog |
| `seeds/common/001_bootstrap.sql` | Platform category seed (`tenant_id=0`) |
| `seeds/common/002_agent_catalog.sql` | Official MCP server catalog seed |
| `seeds/common/003_mcp_connector_catalog.sql` | Connector marketplace catalog seed (generated) |
| `database.manifest.json` | Lifecycle SPI manifest |

SQLite baseline is intentionally omitted; MCP persistence is PostgreSQL-only.

## Active Tables

| Module | Table |
| --- | --- |
| Registry | `ai_mcp_server_category`, `ai_mcp_server` |
| Connector | `ai_mcp_connector` |
| Capability | `ai_mcp_tool`, `ai_mcp_resource`, `ai_mcp_prompt` |
| Observability | `ai_mcp_invocation_log` |
| Catalog | `ai_mcp_catalog_entry`, `ai_mcp_catalog_server`, `ai_mcp_catalog_prompt` |
| Visibility | `ai_mcp_visibility_policy`, `ai_mcp_visibility_grant` |
| Featured curation | `ai_mcp_featured_shelf`, `ai_mcp_featured_shelf_item` |

Planned, not yet in the baseline DDL or the contract registry:
`ai_mcp_server_binding`, `ai_mcp_tool_approval`, `ai_mcp_capability_sync_job`.
The registry tracks exactly the 14 tables the baseline creates, so
`pnpm db:materialize:contract` does not emit planned tables.

## Connector marketplace catalog

`catalog/catalog.json` is the canonical, checked-in copy of the third-party
connector marketplace catalog. Provenance and the connector-category mapping are
recorded in `catalog/README.md`; this module owns the data, and every consumer
reads it back from these tables instead of bundling its own roster.

| Table | One row per | Natural key |
| --- | --- | --- |
| `ai_mcp_catalog_entry` | Connector descriptor (published or not) | `(tenant_id, organization_id, entry_key)` |
| `ai_mcp_catalog_server` | MCP server endpoint of a connector | `(tenant_id, entry_id, server_key)` |
| `ai_mcp_catalog_prompt` | Prompt template of a connector | `(tenant_id, entry_id, prompt_key)` |

- `ai_mcp_catalog_server.entry_id` and `ai_mcp_catalog_prompt.entry_id` reference
  `ai_mcp_catalog_entry.id`. This baseline declares no foreign keys, so the
  relation is an application-enforced ownership edge: children are written in the
  same seed transaction as their entry and never move to another entry.
- `entry_key` is the marketplace connector id (`qcc-company`, `pkulaw-legal`, ...).
  It is the stable join key for connections and saved user state; renaming one is
  a data migration, not an edit.
- `published = FALSE` keeps an entry out of the marketplace listing while
  connections already installed from it keep working.
  `idx_ai_mcp_catalog_entry_tenant_list` serves the published listing, and
  `idx_ai_mcp_catalog_entry_category` serves category filtering.
- `command_ref` and `args_json` carry the launch command of a `stdio` server;
  `url` is NULL for `stdio` and set for `streamable-http`.
  `oauth_resource` and `oauth_token_env` keep the OAuth resource identity
  separate from the request URL.
- `prompt_variables_json` is the prompt form definition. The `{{variable}}`
  placeholders inside `ai_mcp_catalog_prompt.text` are substituted by the client
  at insertion time and are stored verbatim.

Catalog seeds are generated from the canonical catalog and MUST NOT be
hand-edited:

```bash
node tools/mcp_catalog_seed.mjs          # regenerate seeds from catalog/catalog.json
node tools/mcp_catalog_seed.mjs --check  # fail when the seeds drift from the catalog
```

The connector marketplace needs two categories that the seeded taxonomy did not
have: `finance` (`sort_order` 17) and `other` (`sort_order` 18). They ship in
`seeds/common/003_mcp_connector_catalog.sql` with their `zh-CN` and `en-US`
display in the locale seeds.

## Role assignment

`ai_mcp_server.allowed_role_codes` is a JSONB array of IAM role codes allowed to
see and use the server. An empty array is the default and means every role.
Role codes follow `^[a-z][a-z0-9_.-]{0,127}$` and are stored normalized by the
application; a GIN index serves role-membership filtering.

## Presentation media

`ai_mcp_server.cover_ref` is the single cover image reference (empty when unset)
and `ai_mcp_server.screenshot_refs` is a JSONB array of at most eight screenshot
references rendered like an app store gallery. Both accept a canonical
`drive://spaces/{spaceId}/nodes/{nodeId}` reference or an `http(s)` URL; the
application validates the bound and rejects other schemes or empty entries.

## Bootstrap

```bash
pnpm db:validate
pnpm db:bootstrap   # or db:migrate + db:seed
pnpm db:drift:check
```

Runtime IDs are assigned by the application (`sdkwork-id-core` Snowflake + `sdkwork-utils-rust` UUID), not database sequences.
Seed rows use reserved deterministic ids (see `catalog/README.md`), never runtime snowflake ids.

## Related Specs

- `../sdkwork-specs/DATABASE_SPEC.md`
- `../sdkwork-specs/DATABASE_FRAMEWORK_SPEC.md`
- `../sdkwork-specs/MIGRATION_SPEC.md`
- `../sdkwork-specs/EXPERTS_CATALOG_SPEC.md` (catalog ownership and generate/check pattern)
- `../docs/architecture/tech/TECH_ARCHITECTURE.md`

## Initialization state

This module is in **initialization state** for greenfield deployments:

1. **Baseline** — `database/ddl/baseline/{engine}/0001_mcp_baseline.sql` contains the full DDL snapshot.
2. **Migrations** - `database/migrations/{engine}/` carries 18 ordered incremental migration(s); the committed baseline plus these migrations replay to the current contract.
3. **Drift** — run `pnpm db:drift:check` before release.

## Commands

```bash
pnpm run db:validate
pnpm run db:materialize:contract
pnpm run db:plan
pnpm run db:init
pnpm run db:migrate
pnpm run db:seed
pnpm run db:status
pnpm run db:drift:check
```
