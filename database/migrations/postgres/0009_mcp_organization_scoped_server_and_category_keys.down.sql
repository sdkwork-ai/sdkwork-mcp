-- sdkwork:migration
-- id: 0009_mcp_organization_scoped_server_and_category_keys
-- engine: postgres
-- module: sdkwork-mcp
-- purpose: Restore the tenant-wide server/category natural keys. This requires
--   that no two organizations own the same server_key/category_code.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: table
-- lock_timeout: 5s
-- statement_timeout: 60s

BEGIN;

ALTER TABLE ai_mcp_server
    DROP CONSTRAINT IF EXISTS uk_ai_mcp_server_tenant_org_key;
ALTER TABLE ai_mcp_server
    DROP CONSTRAINT IF EXISTS ai_mcp_server_tenant_id_server_key_key;
ALTER TABLE ai_mcp_server
    ADD CONSTRAINT ai_mcp_server_tenant_id_server_key_key
    UNIQUE (tenant_id, server_key);

ALTER TABLE ai_mcp_server_category
    DROP CONSTRAINT IF EXISTS uk_ai_mcp_server_category_tenant_org_code;
ALTER TABLE ai_mcp_server_category
    DROP CONSTRAINT IF EXISTS ai_mcp_server_category_tenant_id_category_code_key;
ALTER TABLE ai_mcp_server_category
    ADD CONSTRAINT ai_mcp_server_category_tenant_id_category_code_key
    UNIQUE (tenant_id, category_code);

COMMIT;
