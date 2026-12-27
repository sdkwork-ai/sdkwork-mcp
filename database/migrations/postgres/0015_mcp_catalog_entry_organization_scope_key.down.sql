-- sdkwork:migration
-- id: 0015_mcp_catalog_entry_organization_scope_key
-- engine: postgres
-- module: sdkwork-mcp
-- purpose: Restore the tenant-wide catalog entry natural key. This requires
--   that no two organizations own the same entry_key.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: table
-- lock_timeout: 5s
-- statement_timeout: 60s

BEGIN;

ALTER TABLE ai_mcp_catalog_entry
    DROP CONSTRAINT IF EXISTS uk_ai_mcp_catalog_entry_tenant_org_key;
ALTER TABLE ai_mcp_catalog_entry
    DROP CONSTRAINT IF EXISTS ai_mcp_catalog_entry_tenant_id_entry_key;
ALTER TABLE ai_mcp_catalog_entry
    ADD CONSTRAINT ai_mcp_catalog_entry_tenant_id_entry_key
    UNIQUE (tenant_id, entry_key);

COMMIT;
