-- sdkwork:migration
-- id: 0004_mcp_connector_catalog
-- engine: postgres
-- module: sdkwork-mcp
-- purpose: Materialize the connector marketplace catalog (entries, their MCP
--   server endpoints and their prompt templates) for databases anchored on an
--   earlier baseline. The tables first shipped inside the 0001 baseline, which
--   is immutable once anchored, so existing deployments never received them and
--   the connector catalog seeds failed with
--   'relation "ai_mcp_catalog_entry" does not exist'. Every statement is
--   idempotent, so a fresh database that already got the baseline objects is
--   unaffected. This module declares no foreign keys; entry_id references are
--   by value and ownership is enforced by the application.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: lightweight
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

CREATE TABLE IF NOT EXISTS ai_mcp_catalog_entry (
    id BIGINT NOT NULL PRIMARY KEY,
    uuid VARCHAR(64) NOT NULL,
    tenant_id BIGINT NOT NULL,
    organization_id BIGINT NOT NULL DEFAULT 0,
    entry_key VARCHAR(128) NOT NULL,
    name VARCHAR(255) NOT NULL,
    vendor VARCHAR(255) NOT NULL DEFAULT '',
    category_code VARCHAR(128),
    icon_ref VARCHAR(512),
    homepage VARCHAR(512),
    summary TEXT,
    description TEXT,
    tags_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    auth_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    prompt_variables_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    featured BOOLEAN NOT NULL DEFAULT FALSE,
    published BOOLEAN NOT NULL DEFAULT TRUE,
    sort_order INTEGER NOT NULL DEFAULT 0,
    lifecycle_status SMALLINT NOT NULL DEFAULT 1,
    version BIGINT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    deleted_at TIMESTAMPTZ,
    UNIQUE (uuid),
    UNIQUE (tenant_id, entry_key),
    CONSTRAINT ck_ai_mcp_catalog_entry_tags CHECK (jsonb_typeof(tags_json) = 'array'),
    CONSTRAINT ck_ai_mcp_catalog_entry_auth CHECK (jsonb_typeof(auth_json) = 'object'),
    CONSTRAINT ck_ai_mcp_catalog_entry_variables CHECK (jsonb_typeof(prompt_variables_json) = 'array')
);

CREATE TABLE IF NOT EXISTS ai_mcp_catalog_server (
    id BIGINT NOT NULL PRIMARY KEY,
    uuid VARCHAR(64) NOT NULL,
    tenant_id BIGINT NOT NULL,
    organization_id BIGINT NOT NULL DEFAULT 0,
    entry_id BIGINT NOT NULL,
    server_key VARCHAR(128) NOT NULL,
    server_name VARCHAR(255) NOT NULL,
    url TEXT,
    command_ref VARCHAR(255),
    args_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    transport VARCHAR(64) NOT NULL DEFAULT 'streamable-http',
    headers_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    env_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    oauth_resource VARCHAR(512),
    oauth_token_env VARCHAR(128),
    credential_bindings_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    header_credential_bindings_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    sort_order INTEGER NOT NULL DEFAULT 0,
    lifecycle_status SMALLINT NOT NULL DEFAULT 1,
    version BIGINT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    deleted_at TIMESTAMPTZ,
    UNIQUE (uuid),
    UNIQUE (tenant_id, entry_id, server_key),
    CONSTRAINT ck_ai_mcp_catalog_server_headers CHECK (jsonb_typeof(headers_json) = 'object'),
    CONSTRAINT ck_ai_mcp_catalog_server_env CHECK (jsonb_typeof(env_json) = 'object'),
    CONSTRAINT ck_ai_mcp_catalog_server_args CHECK (jsonb_typeof(args_json) = 'array'),
    CONSTRAINT ck_ai_mcp_catalog_server_bindings CHECK (jsonb_typeof(credential_bindings_json) = 'object'),
    CONSTRAINT ck_ai_mcp_catalog_server_header_bindings CHECK (jsonb_typeof(header_credential_bindings_json) = 'object')
);

CREATE TABLE IF NOT EXISTS ai_mcp_catalog_prompt (
    id BIGINT NOT NULL PRIMARY KEY,
    uuid VARCHAR(64) NOT NULL,
    tenant_id BIGINT NOT NULL,
    organization_id BIGINT NOT NULL DEFAULT 0,
    entry_id BIGINT NOT NULL,
    prompt_key VARCHAR(128) NOT NULL,
    server_key VARCHAR(128),
    title VARCHAR(255) NOT NULL,
    text TEXT NOT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0,
    lifecycle_status SMALLINT NOT NULL DEFAULT 1,
    version BIGINT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    deleted_at TIMESTAMPTZ,
    UNIQUE (uuid),
    UNIQUE (tenant_id, entry_id, prompt_key)
);

CREATE INDEX IF NOT EXISTS idx_ai_mcp_catalog_entry_tenant_list
    ON ai_mcp_catalog_entry (tenant_id, published, sort_order);

CREATE INDEX IF NOT EXISTS idx_ai_mcp_catalog_entry_category
    ON ai_mcp_catalog_entry (tenant_id, category_code)
    WHERE deleted_at IS NULL;

CREATE INDEX IF NOT EXISTS idx_ai_mcp_catalog_server_entry
    ON ai_mcp_catalog_server (tenant_id, entry_id, sort_order);

CREATE INDEX IF NOT EXISTS idx_ai_mcp_catalog_prompt_entry
    ON ai_mcp_catalog_prompt (tenant_id, entry_id, sort_order);

CREATE INDEX IF NOT EXISTS idx_ai_mcp_server_category_tree
    ON ai_mcp_server_category (tenant_id, parent_id, sort_order)
    WHERE deleted_at IS NULL;

COMMIT;
