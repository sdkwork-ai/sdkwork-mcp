-- sdkwork:migration
-- id: 0017_mcp_server_tool_scope_indexes
-- engine: postgres
-- module: mcp
-- purpose: Reconcile the MCP server/tool uuid, organization-scope, and list indexes introduced by the early cloudrouter 0041 migration on the sibling-owned tables so fresh MCP baseline installs match databases that ran that migration.
-- reversible: false
-- rollback: forward-fix (the indexes are additive read indexes on MCP-owned tables; removing them would restore the fresh-vs-migrated drift)
-- transactional: true
-- lock: share (plain CREATE INDEX takes SHARE on the table for the build)
-- lock_timeout: 5s
-- statement_timeout: 60s

BEGIN;

CREATE UNIQUE INDEX IF NOT EXISTS uk_ai_mcp_server_uuid
    ON ai_mcp_server (uuid);
CREATE UNIQUE INDEX IF NOT EXISTS uk_ai_mcp_server_scope_key
    ON ai_mcp_server (tenant_id, organization_id, server_key);
CREATE INDEX IF NOT EXISTS idx_ai_mcp_server_scope_updated
    ON ai_mcp_server (tenant_id, organization_id, updated_at, id);
CREATE INDEX IF NOT EXISTS idx_ai_mcp_server_scope_category
    ON ai_mcp_server (tenant_id, organization_id, category_id);

CREATE UNIQUE INDEX IF NOT EXISTS uk_ai_mcp_tool_uuid
    ON ai_mcp_tool (uuid);
CREATE UNIQUE INDEX IF NOT EXISTS uk_ai_mcp_tool_scope_key
    ON ai_mcp_tool (tenant_id, organization_id, server_id, tool_key);
CREATE INDEX IF NOT EXISTS idx_ai_mcp_tool_scope_sort
    ON ai_mcp_tool (tenant_id, organization_id, server_id, sort_weight, id);

COMMIT;
