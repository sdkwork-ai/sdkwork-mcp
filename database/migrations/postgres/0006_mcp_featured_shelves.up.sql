-- sdkwork:migration
-- id: 0006_mcp_featured_shelves
-- engine: postgres
-- module: sdkwork-mcp
-- purpose: Give MCP curation its own model. A featured placement is a shelf that
--   holds either exactly one item (`kind = item`) or a collection of items in
--   curation order (`kind = collection`). The scope is fixed to `mcp`, because
--   this store belongs to the MCP catalog; the shared
--   `sdkwork-featured-contract` record is the cross-catalog shape. Members are
--   logical `serverKey` references resolved by this catalog, never foreign keys
--   into another surface. The schema carries the same columns and semantics as
--   the skills and plugins featured stores, so Admin and consuming surfaces read
--   one curation model.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: lightweight
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

-- One curated MCP placement: a single item or a collection of items.
CREATE TABLE IF NOT EXISTS ai_mcp_featured_shelf (
    id BIGINT NOT NULL PRIMARY KEY,
    uuid VARCHAR(64) NOT NULL,
    tenant_id BIGINT NOT NULL,
    organization_id BIGINT NOT NULL DEFAULT 0,
    -- Stable handle the catalog and the Admin surface address a shelf by.
    shelf_code VARCHAR(128) NOT NULL,
    -- Which catalog this shelf curates. Fixed to the MCP catalog.
    scope VARCHAR(32) NOT NULL DEFAULT 'mcp',
    -- Presentation intent: a single card ('item') or a collection card that
    -- opens its member list ('collection').
    kind VARCHAR(16) NOT NULL DEFAULT 'item',
    title VARCHAR(255) NOT NULL,
    description TEXT,
    title_locales_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    description_locales_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    artwork_url VARCHAR(1024),
    sort_order INTEGER NOT NULL DEFAULT 0,
    visibility VARCHAR(16) NOT NULL DEFAULT 'public',
    allowed_role_codes_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    lifecycle_status SMALLINT NOT NULL DEFAULT 1,
    version BIGINT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    deleted_at TIMESTAMPTZ,
    UNIQUE (uuid),
    UNIQUE (tenant_id, scope, shelf_code),
    CONSTRAINT ck_mcp_featured_shelf_scope CHECK (scope = 'mcp'),
    CONSTRAINT ck_mcp_featured_shelf_kind CHECK (kind IN ('item', 'collection')),
    CONSTRAINT ck_mcp_featured_shelf_visibility
        CHECK (visibility IN ('private', 'organization', 'tenant', 'public')),
    CONSTRAINT ck_mcp_featured_shelf_title_locales
        CHECK (jsonb_typeof(title_locales_json) = 'object'),
    CONSTRAINT ck_mcp_featured_shelf_description_locales
        CHECK (jsonb_typeof(description_locales_json) = 'object'),
    CONSTRAINT ck_mcp_featured_shelf_roles
        CHECK (jsonb_typeof(allowed_role_codes_json) = 'array')
);

-- The members of a shelf. A single-item shelf holds exactly one row; a
-- collection holds one row per member. item_key is an MCP `serverKey`, a
-- logical reference the catalog resolves, never a cross-surface foreign key.
CREATE TABLE IF NOT EXISTS ai_mcp_featured_shelf_item (
    id BIGINT NOT NULL PRIMARY KEY,
    uuid VARCHAR(64) NOT NULL,
    tenant_id BIGINT NOT NULL,
    featured_id BIGINT NOT NULL,
    item_key VARCHAR(128) NOT NULL,
    display_name VARCHAR(255),
    display_description TEXT,
    sort_order INTEGER NOT NULL DEFAULT 0,
    -- Whether a one-click "install the collection" includes this member.
    install_with_collection BOOLEAN NOT NULL DEFAULT TRUE,
    attributes_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    lifecycle_status SMALLINT NOT NULL DEFAULT 1,
    version BIGINT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    deleted_at TIMESTAMPTZ,
    UNIQUE (uuid),
    UNIQUE (featured_id, item_key),
    CONSTRAINT ck_mcp_featured_shelf_item_attributes
        CHECK (jsonb_typeof(attributes_json) = 'object')
);

CREATE INDEX IF NOT EXISTS idx_mcp_featured_shelf_tenant_scope
    ON ai_mcp_featured_shelf (tenant_id, scope, lifecycle_status, sort_order);

CREATE INDEX IF NOT EXISTS idx_mcp_featured_shelf_item_featured
    ON ai_mcp_featured_shelf_item (featured_id, sort_order);

-- Reverse lookup: every shelf an MCP server is curated into.
CREATE INDEX IF NOT EXISTS idx_mcp_featured_shelf_item_key
    ON ai_mcp_featured_shelf_item (tenant_id, item_key);

COMMIT;
