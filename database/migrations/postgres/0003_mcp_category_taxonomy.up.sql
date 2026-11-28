-- sdkwork:migration
-- id: 0003_mcp_category_taxonomy
-- engine: postgres
-- module: sdkwork-mcp
-- purpose: Give MCP server categories the shared taxonomy fields used by every
--   AI-foundation category admin surface: tags and free-form attributes.
--   Hierarchy already exists through parent_id; this migration adds the
--   presentation fields so the connector category page can align with plugin,
--   skill and agent categories without duplicating that tree relation.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: lightweight
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

ALTER TABLE ai_mcp_server_category
    ADD COLUMN IF NOT EXISTS tags_json JSONB NOT NULL DEFAULT '[]'::jsonb;

ALTER TABLE ai_mcp_server_category
    ADD COLUMN IF NOT EXISTS attributes_json JSONB NOT NULL DEFAULT '{}'::jsonb;

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1
        FROM pg_constraint
        WHERE conname = 'ck_ai_mcp_server_category_tags'
          AND conrelid = 'ai_mcp_server_category'::regclass
    ) THEN
        ALTER TABLE ai_mcp_server_category
            ADD CONSTRAINT ck_ai_mcp_server_category_tags
            CHECK (jsonb_typeof(tags_json) = 'array');
    END IF;

    IF NOT EXISTS (
        SELECT 1
        FROM pg_constraint
        WHERE conname = 'ck_ai_mcp_server_category_attributes'
          AND conrelid = 'ai_mcp_server_category'::regclass
    ) THEN
        ALTER TABLE ai_mcp_server_category
            ADD CONSTRAINT ck_ai_mcp_server_category_attributes
            CHECK (jsonb_typeof(attributes_json) = 'object');
    END IF;
END
$$;

UPDATE ai_mcp_server_category
SET tags_json = '[]'::jsonb
WHERE tags_json IS NULL OR jsonb_typeof(tags_json) <> 'array';

UPDATE ai_mcp_server_category
SET attributes_json = '{}'::jsonb
WHERE attributes_json IS NULL OR jsonb_typeof(attributes_json) <> 'object';

CREATE INDEX IF NOT EXISTS idx_ai_mcp_server_category_tree
    ON ai_mcp_server_category (tenant_id, parent_id, sort_order)
    WHERE deleted_at IS NULL;

COMMIT;
