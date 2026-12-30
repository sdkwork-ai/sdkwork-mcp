-- sdkwork:migration
-- id: 0011_mcp_visibility_policy_organization_scope
-- engine: postgres
-- module: sdkwork-mcp
-- purpose: Scope the MCP role-restriction visibility policy by organization.
--   Existing tenant-wide policy rows become organization 0 (tenant-level)
--   rows and remain valid.
-- reversible: true
-- rollback: down-migration (requires at most one policy row per tenant)
-- transactional: true
-- lock: table
-- lock_timeout: 5s
-- statement_timeout: 60s

BEGIN;

ALTER TABLE ai_mcp_visibility_policy
    ADD COLUMN IF NOT EXISTS organization_id BIGINT NOT NULL DEFAULT 0;
ALTER TABLE ai_mcp_visibility_policy
    DROP CONSTRAINT IF EXISTS mcp_visibility_policy_pkey;
ALTER TABLE ai_mcp_visibility_policy
    ADD PRIMARY KEY (tenant_id, organization_id);

COMMIT;
