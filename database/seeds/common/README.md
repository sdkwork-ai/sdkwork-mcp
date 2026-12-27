# Common seed scripts

Locale-agnostic seed SQL referenced from `seeds/seed.manifest.json` profiles.

| File | Contents |
| --- | --- |
| `001_bootstrap.sql` | Platform-level bootstrap rows (`tenant_id=0`) |
| `002_agent_catalog.sql` | Official MCP server catalog: 16 categories, servers, draft connectors |
| `003_mcp_connector_catalog.sql` | Connector marketplace catalog: 2 added categories, 7 entries, 22 servers, 44 prompts |

`003_mcp_connector_catalog.sql` is generated from
`database/catalog/catalog.json` by `tools/mcp_catalog_seed.mjs`; do not edit it
by hand. The locale files layer display copy on top:

- `seeds/locales/zh-CN/002_mcp_connector_catalog_display.sql` — the catalog's Chinese copy
- `seeds/locales/en-US/002_mcp_connector_catalog_display.sql` — English display

```bash
node tools/mcp_catalog_seed.mjs          # regenerate this seed and the locale seeds
node tools/mcp_catalog_seed.mjs --check  # fail when they drift from the catalog
```

Every script is idempotent: category rows upsert on
`(tenant_id, organization_id, category_code)`, entries on
`(tenant_id, organization_id, entry_key)`, servers on
`(tenant_id, entry_id, server_key)`, and prompts on
`(tenant_id, entry_id, prompt_key)`.
