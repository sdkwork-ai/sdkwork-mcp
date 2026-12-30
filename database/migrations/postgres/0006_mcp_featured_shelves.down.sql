-- sdkwork:migration
-- id: 0006_mcp_featured_shelves
-- engine: postgres
-- module: sdkwork-mcp
-- purpose: Drop the MCP featured-shelf store. Members are dropped first so the
--   reversal never depends on cascading deletes. This down migration is lossy
--   by nature (curation is operator-authored data), and it mirrors the up
--   migration exactly.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: lightweight
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

DROP TABLE IF EXISTS ai_mcp_featured_shelf_item;
DROP TABLE IF EXISTS ai_mcp_featured_shelf;

COMMIT;
