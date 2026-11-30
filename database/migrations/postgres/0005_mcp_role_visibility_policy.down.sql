-- sdkwork:migration
-- id: 0005_mcp_role_visibility_policy
-- engine: postgres
-- module: sdkwork-mcp
-- purpose: Preserve MCP server visibility data on reversal. Dropping the grant
--   table would destroy every tenant's role assignment, so this down migration
--   deliberately performs no DDL. The policy switch can be turned off through
--   the admin API instead.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: lightweight
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

-- Intentionally no-op: the grant table and policy switch are retained.
SELECT 1;

COMMIT;
