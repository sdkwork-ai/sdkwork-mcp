-- sdkwork:migration
-- id: 0011_mcp_visibility_policy_organization_scope
-- engine: postgres
-- module: sdkwork-mcp
-- purpose: Restore the tenant-wide visibility policy primary key.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: table
-- lock_timeout: 5s
-- statement_timeout: 60s

BEGIN;

ALTER TABLE ai_mcp_visibility_policy
    DROP CONSTRAINT IF EXISTS mcp_visibility_policy_pkey;
ALTER TABLE ai_mcp_visibility_policy
    ADD PRIMARY KEY (tenant_id);
ALTER TABLE ai_mcp_visibility_policy
    DROP COLUMN IF EXISTS organization_id;

COMMIT;
