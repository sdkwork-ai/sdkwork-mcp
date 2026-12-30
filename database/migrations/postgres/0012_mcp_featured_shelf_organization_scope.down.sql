-- sdkwork:migration
-- id: 0012_mcp_featured_shelf_organization_scope
-- engine: postgres
-- module: sdkwork-mcp
-- purpose: Restore the tenant-wide featured shelf natural key.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: table
-- lock_timeout: 5s
-- statement_timeout: 60s

BEGIN;

ALTER TABLE ai_mcp_featured_shelf
    DROP CONSTRAINT IF EXISTS uk_mcp_featured_shelf_tenant_org_scope_code;
ALTER TABLE ai_mcp_featured_shelf
    DROP CONSTRAINT IF EXISTS mcp_featured_shelf_tenant_id_scope_shelf_code_key;
ALTER TABLE ai_mcp_featured_shelf
    ADD CONSTRAINT mcp_featured_shelf_tenant_id_scope_shelf_code_key
    UNIQUE (tenant_id, scope, shelf_code);

COMMIT;
