# Connector marketplace catalog

`catalog.json` in this directory is the **canonical, checked-in copy** of the
connector marketplace catalog. `sdkwork-mcp` owns this data: the tables
`ai_mcp_catalog_entry`, `ai_mcp_catalog_server`, and `ai_mcp_catalog_prompt`
are seeded from it, and every consumer reads the catalog from the MCP module
instead of bundling its own roster.

The ownership and generate/check model follows
`../../../sdkwork-specs/EXPERTS_CATALOG_SPEC.md`: one canonical catalog, one
generator, committed generated seeds, and a drift gate.

## Provenance

| Field | Value |
| --- | --- |
| Upstream | `duhu2000/dsh-mcp-connector` |
| Upstream version | `0.2.120` |
| Upstream path | `catalog/catalog.json` |
| Imported | Verbatim copy, `schemaVersion` `1` and `connectors[]` unchanged |
| `sha256` | `0c5e30276d65c9fbf777af34a0901027f546f849c1ea52acaa80f8f24b6a22eb` |

No `catalogRevision` field is added to the JSON, so the file stays byte-identical
to the upstream catalog and a re-sync is a plain copy. Provenance lives here and
the catalog data revision is the `i18nVersion` recorded in
`../seeds/seed.manifest.json`.

The upstream `registry/catalog.json` and `registry/connectors/*.json` are a
different, smaller set (three connectors) and are not the source of this copy;
`catalog/catalog.json` is.

## Contents

| Count | Item |
| --- | --- |
| 7 | Connector entries (6 published, 1 unlisted with `published=false`) |
| 22 | MCP server endpoints |
| 44 | Prompt templates |

The unlisted `legacy-internal` entry is imported like every other entry and keeps
`published = FALSE`; it exercises the "unlisted" read path and must not be
dropped from the catalog.

## Category mapping

The upstream catalog labels categories in Chinese. They map onto the MCP
taxonomy seeded by `../seeds/common/002_agent_catalog.sql`, plus two categories
added by this catalog:

| Connector category (zh) | `category_code` | zh name | en name |
| --- | --- | --- | --- |
| 企业数据 | `enterprise` | 企业服务 | Enterprise Services |
| 法律合规 | `legal` | 法律法务 | Legal & Compliance |
| 效率工具 | `productivity` | 效率工具 | Productivity |
| 金融投资 | `finance` (new, `sort_order` 17) | 金融投资 | Finance & Investment |
| 其他 | `other` (new, `sort_order` 18) | 其他 | Other |

`enterprise`, `legal`, and `productivity` already carry display names from
`001_agent_catalog_display.sql` (企业服务 / Enterprise Services, 法律法务 / Legal,
效率与办公 / Productivity and Office). This mapping is the connector-side label
contract and does not rewrite those existing names. `finance` and `other` are new
categories whose display names match the table above; they ship in
`../seeds/common/003_mcp_connector_catalog.sql` with icons `LineChart` and
`Shapes` and localized in the locale seeds.

## Identity conventions

Everything is derived, never random, so regenerating unchanged catalog data is
byte-stable and `--check` is a usable drift gate.

| Item | Value |
| --- | --- |
| Tenant / organization | `100001` / `0` |
| Seed actor | `created_by = updated_by = 1` |
| Seed instant | `2026-11-28T00:00:00+08:00` (fixed, never wall-clock) |
| Entry ids | `540000000000000001` … `540000000000000007`, in catalog order |
| Server ids | `541000000000000001` … `541000000000000022`, in catalog order |
| Prompt ids | `542000000000000001` … `542000000000000044`, in catalog order |
| Category ids | `539000000000000017` (`finance`), `539000000000000018` (`other`) |

- `uuid` is an RFC 4122 version 5 shape over
  `<tenant>|<entry_key>|<kind>|<key>` with a frozen namespace, implemented in
  `tools/mcp_catalog_seed.mjs`. `kind` is `entry`, `server`, `prompt`, or
  `category`; `key` is the entry key, the server key, the prompt key, or the
  category code.
- `entry_key` is the upstream connector `id` (`qcc-company`, `pkulaw-legal`, ...).
- `prompt_key` is positional within its entry (`prompt-001`, `prompt-002`, ...).
  The prompt title is the human identity; reordering prompts upstream is a data
  change that the generator records in one diff.
- Servers keep their upstream `server_key`. A `stdio` server stores its launch
  command in `command_ref` and its arguments in `args_json` with `url` NULL.

## Generated files

`node tools/mcp_catalog_seed.mjs` writes, and `--check` verifies, exactly these
files:

| File | Contents |
| --- | --- |
| `../seeds/common/003_mcp_connector_catalog.sql` | The two new categories, 7 entries, 22 servers, 44 prompts |
| `../seeds/locales/zh-CN/002_mcp_connector_catalog_display.sql` | Chinese entry and category display (the catalog copy) |
| `../seeds/locales/en-US/002_mcp_connector_catalog_display.sql` | English entry and category display |
| `../seeds/seed.manifest.json` | `i18nVersion`, locale set versions, file lists, `sha256` checksums, `standard` profile |

Locale set checksums are the SHA-256 of the concatenated locale seed files in
manifest order, which is the rule the committed seeds already follow.

## Re-sync workflow

```bash
# 1. Copy the upstream catalog over the canonical copy (verbatim).
#    Source: plugins/dsh-mcp-connector/catalog/catalog.json at the plugin version
#    recorded above.
# 2. Regenerate the seeds and the seed manifest from the new catalog.
node tools/mcp_catalog_seed.mjs
# 3. Confirm the committed files now match the catalog.
node tools/mcp_catalog_seed.mjs --check
# 4. Validate the database contract, then review and commit the diff.
pnpm db:validate
```

Rules:

1. Edit the catalog here first. A seed row that is not generated from
   `catalog.json` is a defect.
2. Hand-editing a generated seed file is a defect; `--check` fails on it.
3. A new upstream connector needs no generator change. A new upstream **category
   label** needs a `CATEGORY_BY_LABEL` entry, a platform category, and both
   locale display strings in `tools/mcp_catalog_seed.mjs`; the generator fails
   loudly on an unmapped label rather than dropping the connector.
4. A new connector entry needs English display copy in `EN_DISPLAY`; the
   generator fails when an entry has no translation or an empty
   `name`/`summary`/`description` in either locale.
