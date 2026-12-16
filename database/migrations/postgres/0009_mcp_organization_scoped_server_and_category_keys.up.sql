-- sdkwork:migration
-- id: 0009_mcp_organization_scoped_server_and_category_keys
-- engine: postgres
-- module: sdkwork-mcp
-- purpose: Scope MCP server and category natural keys by organization so two
--   organizations in one tenant can own the same server_key/category_code and
--   an organization admin write can never upsert another organization's row.
--   Existing rows are tenant-level (organization_id = 0) and remain valid.
-- reversible: true
-- rollback: down-migration (the old tenant-wide unique keys can only be
--   restored while no two organizations own the same natural key)
-- transactional: true
-- lock: table
-- lock_timeout: 5s
-- statement_timeout: 60s

BEGIN;

ALTER TABLE ai_mcp_server_category
    DROP CONSTRAINT IF EXISTS ai_mcp_server_category_tenant_id_category_code_key;
ALTER TABLE ai_mcp_server_category
    DROP CONSTRAINT IF EXISTS uk_ai_mcp_server_category_tenant_org_code;
ALTER TABLE ai_mcp_server_category
    ADD CONSTRAINT uk_ai_mcp_server_category_tenant_org_code
    UNIQUE (tenant_id, organization_id, category_code);

ALTER TABLE ai_mcp_server
    DROP CONSTRAINT IF EXISTS ai_mcp_server_tenant_id_server_key_key;
ALTER TABLE ai_mcp_server
    DROP CONSTRAINT IF EXISTS uk_ai_mcp_server_tenant_org_key;
ALTER TABLE ai_mcp_server
    ADD CONSTRAINT uk_ai_mcp_server_tenant_org_key
    UNIQUE (tenant_id, organization_id, server_key);

COMMIT;
