-- sdkwork:migration
-- id: 0010_mcp_invocation_idempotency_organization_scope
-- engine: postgres
-- module: sdkwork-mcp
-- purpose: Restore the tenant-wide invocation idempotency index.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: table
-- lock_timeout: 5s
-- statement_timeout: 60s

BEGIN;

DROP INDEX IF EXISTS uk_ai_mcp_invocation_log_idempotency;
CREATE UNIQUE INDEX uk_ai_mcp_invocation_log_idempotency
    ON ai_mcp_invocation_log (tenant_id, idempotency_key)
    WHERE idempotency_key IS NOT NULL;

COMMIT;
