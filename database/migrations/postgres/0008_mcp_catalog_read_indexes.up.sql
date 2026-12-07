-- sdkwork:migration
-- id: 0008_mcp_catalog_read_indexes
-- engine: postgres
-- module: sdkwork-mcp
-- purpose: Serve the marketplace catalog read path from indexes instead of
--   sequential scans. The published entry page filters one tenant's entries by
--   category and keyword, orders them by sort_order/entry_key and resolves the
--   category label through ai_mcp_server_category; the mount and prompt batches
--   read every child of a page by entry id. The keyword predicate is a single
--   folded ILIKE over the entry text, so pg_trgm is a prerequisite: this file
--   installs it with CREATE EXTENSION IF NOT EXISTS when the migration role may
--   do so, and a managed cluster whose extensions are provisioned out of band
--   must enable pg_trgm in the release DDL step before this file runs. The
--   lifecycle manifest declares autoMigrate: false, so the release DDL step
--   applies this migration; the boot path never does. Indexes only.
-- reversible: true
-- rollback: down-migration (indexes carry no data; the paired down migration
--   drops them and keeps pg_trgm, which is cluster-wide and may have other
--   owners)
-- transactional: true
-- lock: table
-- lock_timeout: 5s
-- statement_timeout: 120s

BEGIN;

-- pg_trgm serves the `ILIKE '%keyword%'` folded-text predicate. No SDKWork
-- module baseline installs it today, so the release DDL step must provide it
-- (or the migration role must be allowed to create it here).
CREATE EXTENSION IF NOT EXISTS pg_trgm;

-- Listing order of the published market page: one tenant, sort_order then
-- entry_key, restricted to the rows the page can return.
CREATE INDEX IF NOT EXISTS idx_ai_mcp_catalog_entry_market_list
    ON ai_mcp_catalog_entry (tenant_id, sort_order, entry_key)
    WHERE deleted_at IS NULL AND published AND lifecycle_status = 1;

-- Category-filtered variant of the same page.
CREATE INDEX IF NOT EXISTS idx_ai_mcp_catalog_entry_market_category
    ON ai_mcp_catalog_entry (tenant_id, category_code, sort_order, entry_key)
    WHERE deleted_at IS NULL AND published AND lifecycle_status = 1;

-- Keyword search: one expression index over every text column the folded ILIKE
-- in CATALOG_ENTRY_PAGE_SQL concatenates. GIN + gin_trgm_ops serves the
-- substring match after the planner folds the expression.
CREATE INDEX IF NOT EXISTS idx_ai_mcp_catalog_entry_search_trgm
    ON ai_mcp_catalog_entry USING GIN ((coalesce(entry_key,'') || ' ' || coalesce(name,'') || ' '
        || coalesce(vendor,'') || ' ' || coalesce(summary,'') || ' ' || coalesce(description,'') || ' '
        || coalesce(tags_json::text,'')) gin_trgm_ops)
    WHERE deleted_at IS NULL AND lifecycle_status = 1;

-- Category-label join: ROW_NUMBER() picks one row per category_code with the
-- tenant's override (tenant_id DESC) ahead of the platform row at tenant 0.
CREATE INDEX IF NOT EXISTS idx_ai_mcp_server_category_label
    ON ai_mcp_server_category (category_code, tenant_id DESC) WHERE deleted_at IS NULL;

-- Batched mounts and prompts of one entry page: every child of the page's entry
-- ids in sort order.
CREATE INDEX IF NOT EXISTS idx_ai_mcp_catalog_server_entry_live
    ON ai_mcp_catalog_server (tenant_id, entry_id, sort_order, server_key)
    WHERE deleted_at IS NULL AND lifecycle_status <> 4;

CREATE INDEX IF NOT EXISTS idx_ai_mcp_catalog_prompt_entry_live
    ON ai_mcp_catalog_prompt (tenant_id, entry_id, sort_order, prompt_key)
    WHERE deleted_at IS NULL AND lifecycle_status <> 4;

COMMIT;
