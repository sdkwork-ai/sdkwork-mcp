-- sdkwork:migration
-- id: 0004_mcp_connector_catalog
-- engine: postgres
-- module: sdkwork-mcp
-- purpose: Revert the connector marketplace catalog objects materialized by
--   0004_mcp_connector_catalog.up.sql. The category tree index is dropped as
--   well because it is part of the same baseline revision.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: lightweight
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

DROP INDEX IF EXISTS idx_ai_mcp_server_category_tree;

DROP INDEX IF EXISTS idx_ai_mcp_catalog_prompt_entry;

DROP INDEX IF EXISTS idx_ai_mcp_catalog_server_entry;

DROP INDEX IF EXISTS idx_ai_mcp_catalog_entry_category;

DROP INDEX IF EXISTS idx_ai_mcp_catalog_entry_tenant_list;

DROP TABLE IF EXISTS ai_mcp_catalog_prompt;

DROP TABLE IF EXISTS ai_mcp_catalog_server;

DROP TABLE IF EXISTS ai_mcp_catalog_entry;

COMMIT;
