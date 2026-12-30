-- sdkwork:migration
-- id: 0005_mcp_role_visibility_policy
-- engine: postgres
-- module: sdkwork-mcp
-- purpose: Replace `ai_mcp_server.allowed_role_codes` with a normalized grant
--   table plus a per-tenant "role restriction" switch. Off means every viewer
--   sees the same published catalog; on means a server with grants is visible
--   only to a viewer holding one of them.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: lightweight
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

CREATE TABLE IF NOT EXISTS ai_mcp_visibility_policy (
    tenant_id                BIGINT NOT NULL PRIMARY KEY,
    role_restriction_enabled BOOLEAN NOT NULL DEFAULT FALSE,
    version                  BIGINT NOT NULL DEFAULT 1,
    updated_at               TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_by               BIGINT NOT NULL DEFAULT 0,
    CONSTRAINT ck_mcp_visibility_policy_version CHECK (version > 0)
);

CREATE TABLE IF NOT EXISTS ai_mcp_visibility_grant (
    tenant_id   BIGINT NOT NULL,
    resource_id BIGINT NOT NULL,
    role_code   VARCHAR(128) NOT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (tenant_id, resource_id, role_code),
    CONSTRAINT ck_mcp_visibility_grant_role_code
        CHECK (role_code ~ '^[a-z][a-z0-9_.-]{0,127}$')
);

CREATE INDEX IF NOT EXISTS idx_mcp_visibility_grant_role
    ON ai_mcp_visibility_grant (tenant_id, role_code, resource_id);

ALTER TABLE ai_mcp_server
    ADD COLUMN IF NOT EXISTS role_restricted BOOLEAN NOT NULL DEFAULT FALSE;

INSERT INTO ai_mcp_visibility_grant (tenant_id, resource_id, role_code)
SELECT s.tenant_id, s.id, lower(btrim(role.code))
FROM ai_mcp_server s
CROSS JOIN LATERAL jsonb_array_elements_text(s.allowed_role_codes) AS role(code)
WHERE btrim(role.code) <> ''
ON CONFLICT (tenant_id, resource_id, role_code) DO NOTHING;

UPDATE ai_mcp_server s
SET role_restricted = EXISTS (
    SELECT 1
    FROM ai_mcp_visibility_grant g
    WHERE g.tenant_id = s.tenant_id AND g.resource_id = s.id
);

ALTER TABLE ai_mcp_server DROP COLUMN IF EXISTS allowed_role_codes;

COMMIT;
