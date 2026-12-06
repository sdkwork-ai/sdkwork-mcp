-- sdkwork:migration
-- id: 0007_mcp_server_media_refs
-- engine: postgres
-- module: sdkwork-mcp
-- purpose: Add the marketplace presentation media of an MCP server: one cover
--   image reference and up to eight screenshot references rendered like an app
--   store gallery. `cover_ref` is empty when unset (NOT NULL DEFAULT ''),
--   `screenshot_refs` is a JSONB array of canonical sdkwork-drive URIs or
--   http(s) URLs. Both are presentation metadata of the server row; they never
--   carry credentials or bucket/object keys.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: lightweight
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

ALTER TABLE ai_mcp_server
    ADD COLUMN IF NOT EXISTS cover_ref VARCHAR(512) NOT NULL DEFAULT '';

ALTER TABLE ai_mcp_server
    ADD COLUMN IF NOT EXISTS screenshot_refs JSONB NOT NULL DEFAULT '[]'::jsonb;

-- Normalize legacy values before the constraints validate them. A previous
-- deployment may have created either column as nullable or with a non-array
-- value; `ADD COLUMN IF NOT EXISTS` does not tighten an existing column.
UPDATE ai_mcp_server
SET cover_ref = ''
WHERE cover_ref IS NULL;

UPDATE ai_mcp_server
SET screenshot_refs = '[]'::jsonb
WHERE screenshot_refs IS NULL OR jsonb_typeof(screenshot_refs) <> 'array';

ALTER TABLE ai_mcp_server
    ALTER COLUMN cover_ref SET NOT NULL;

ALTER TABLE ai_mcp_server
    ALTER COLUMN screenshot_refs SET NOT NULL;

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1
        FROM pg_constraint
        WHERE conname = 'ck_ai_mcp_server_screenshot_refs'
          AND conrelid = 'ai_mcp_server'::regclass
    ) THEN
        ALTER TABLE ai_mcp_server
            ADD CONSTRAINT ck_ai_mcp_server_screenshot_refs
            CHECK (jsonb_typeof(screenshot_refs) = 'array');
    END IF;
END
$$;

COMMIT;
