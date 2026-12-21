-- sdkwork:migration
-- id: 0013_mcp_catalog_tables_baseline_dedup
-- engine: postgres
-- module: sdkwork-mcp
-- purpose: Reverse the catalog convergence migration by dropping the
--   connector-marketplace catalog tables and their indexes. Destructive:
--   only valid for databases anchored on a baseline predating the folded
--   catalog block; never run against a deployment whose baseline already
--   materializes these tables (the canonical baseline copies remain).
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: lightweight
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

DROP INDEX IF EXISTS idx_ai_mcp_catalog_prompt_entry;
DROP INDEX IF EXISTS idx_ai_mcp_catalog_server_entry;
DROP INDEX IF EXISTS idx_ai_mcp_catalog_entry_category;
DROP INDEX IF EXISTS idx_ai_mcp_catalog_entry_tenant_list;
DROP TABLE IF EXISTS ai_mcp_catalog_prompt;
DROP TABLE IF EXISTS ai_mcp_catalog_server;
DROP TABLE IF EXISTS ai_mcp_catalog_entry;

COMMIT;
