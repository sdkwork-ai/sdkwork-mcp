-- sdkwork:migration
-- id: 0015_mcp_catalog_entry_organization_scope_key
-- engine: postgres
-- module: sdkwork-mcp
-- purpose: Scope the marketplace catalog entry natural key by organization so
--   organizations in one tenant can own or override an entry with the same
--   entry_key without upserting or mutating the tenant-global row.
-- reversible: true
-- rollback: down-migration (the old tenant-wide unique key requires that no
--   two organizations own the same entry_key)
-- transactional: true
-- lock: table
-- lock_timeout: 5s
-- statement_timeout: 60s

BEGIN;

ALTER TABLE ai_mcp_catalog_entry
    DROP CONSTRAINT IF EXISTS ai_mcp_catalog_entry_tenant_id_entry_key;
ALTER TABLE ai_mcp_catalog_entry
    DROP CONSTRAINT IF EXISTS uk_ai_mcp_catalog_entry_tenant_org_key;
ALTER TABLE ai_mcp_catalog_entry
    ADD CONSTRAINT uk_ai_mcp_catalog_entry_tenant_org_key
    UNIQUE (tenant_id, organization_id, entry_key);

COMMIT;
