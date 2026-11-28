-- sdkwork:migration
-- id: 0003_mcp_category_taxonomy
-- engine: postgres
-- module: sdkwork-mcp
-- purpose: Preserve category tags and attributes on reversal. Dropping the
--   columns would destroy operator-curated taxonomy presentation data, so this
--   down migration deliberately performs no DDL.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: lightweight
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

-- Intentionally no-op: tags_json, attributes_json, their constraints and the
-- tree index are retained.
SELECT 1;

COMMIT;
