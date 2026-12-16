-- sdkwork:migration
-- id: 0010_mcp_invocation_idempotency_organization_scope
-- engine: postgres
-- module: sdkwork-mcp
-- purpose: Scope invocation idempotency keys by organization. A tenant-wide
--   key lookup could return another organization's recorded request/response
--   payload for the same client-supplied key.
-- reversible: true
-- rollback: down-migration (the old tenant-wide unique key can only be
--   restored while idempotency keys are unique across organizations)
-- transactional: true
-- lock: table
-- lock_timeout: 5s
-- statement_timeout: 60s

BEGIN;

DROP INDEX IF EXISTS uk_ai_mcp_invocation_log_idempotency;
CREATE UNIQUE INDEX uk_ai_mcp_invocation_log_idempotency
    ON ai_mcp_invocation_log (tenant_id, organization_id, idempotency_key)
    WHERE idempotency_key IS NOT NULL;

COMMIT;
