-- sdkwork:migration
-- id: 0012_mcp_featured_shelf_organization_scope
-- engine: postgres
-- module: sdkwork-mcp
-- purpose: Scope featured shelf natural keys and organization lane by
--   organization. Platform/tenant shelves keep organization_id = 0 and remain
--   visible to every organization; an organization owns its own overrides.
-- reversible: true
-- rollback: down-migration (requires no duplicate shelf_code across
--   organizations in one tenant/scope)
-- transactional: true
-- lock: table
-- lock_timeout: 5s
-- statement_timeout: 60s

BEGIN;

ALTER TABLE ai_mcp_featured_shelf
    DROP CONSTRAINT IF EXISTS mcp_featured_shelf_tenant_id_scope_shelf_code_key;
ALTER TABLE ai_mcp_featured_shelf
    DROP CONSTRAINT IF EXISTS uk_mcp_featured_shelf_tenant_org_scope_code;
ALTER TABLE ai_mcp_featured_shelf
    ADD CONSTRAINT uk_mcp_featured_shelf_tenant_org_scope_code
    UNIQUE (tenant_id, organization_id, scope, shelf_code);

COMMIT;
