-- sdkwork:migration
-- id: 0007_mcp_server_media_refs
-- engine: postgres
-- module: sdkwork-mcp
-- purpose: Preserve MCP server presentation media on reversal. Dropping
--   cover_ref or screenshot_refs would destroy operator-uploaded images, so
--   this down migration deliberately performs no DDL and mirrors the
--   data-preserving reversal of 0002_mcp_server_allowed_role_codes.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: lightweight
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

-- Intentionally no-op: cover_ref, screenshot_refs and their constraint are retained.
SELECT 1;

COMMIT;
