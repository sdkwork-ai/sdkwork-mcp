-- sdkwork:migration
-- id: 0014_mcp_public_market_publication
-- engine: postgres
-- module: sdkwork-mcp
-- purpose: Drop the public-market publication tracking columns.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: table
-- lock_timeout: 5s
-- statement_timeout: 60s

BEGIN;

DROP INDEX IF EXISTS idx_ai_mcp_server_public_market_source;

ALTER TABLE ai_mcp_server
    DROP COLUMN IF EXISTS public_market_source_server_id,
    DROP COLUMN IF EXISTS public_market_source_organization_id,
    DROP COLUMN IF EXISTS public_market_public_id;

COMMIT;
