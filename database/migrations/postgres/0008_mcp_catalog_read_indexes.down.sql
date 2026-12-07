-- sdkwork:migration
-- id: 0008_mcp_catalog_read_indexes
-- engine: postgres
-- module: sdkwork-mcp
-- purpose: Drop the catalog read indexes added by 0008. pg_trgm is deliberately
--   retained: it is a cluster-wide extension that other modules or operators may
--   already use, and dropping it is outside this module's ownership.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: table
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

DROP INDEX IF EXISTS idx_ai_mcp_catalog_entry_market_list;
DROP INDEX IF EXISTS idx_ai_mcp_catalog_entry_market_category;
DROP INDEX IF EXISTS idx_ai_mcp_catalog_entry_search_trgm;
DROP INDEX IF EXISTS idx_ai_mcp_server_category_label;
DROP INDEX IF EXISTS idx_ai_mcp_catalog_server_entry_live;
DROP INDEX IF EXISTS idx_ai_mcp_catalog_prompt_entry_live;

COMMIT;
