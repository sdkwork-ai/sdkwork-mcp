import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');

function readText(relativePath) {
  return fs.readFileSync(path.join(repoRoot, relativePath), 'utf8');
}

const UP = 'database/migrations/postgres/0006_mcp_featured_shelves.up.sql';
const DOWN = 'database/migrations/postgres/0006_mcp_featured_shelves.down.sql';
const PREFIX_RENAMES = 'database/migrations/postgres/0018_mcp_prefix_alignment_table_renames.up.sql';
const BACKEND_MANIFEST = 'crates/sdkwork-routes-mcp-backend-api/src/http_route_manifest.rs';
const APP_MANIFEST = 'crates/sdkwork-routes-mcp-app-api/src/http_route_manifest.rs';
const BACKEND_OPENAPI = 'apis/backend-api/mcp/mcp-backend-api.openapi.json';
const APP_OPENAPI = 'apis/app-api/mcp/mcp-app-api.openapi.json';
const POSTGRES = 'crates/sdkwork-intelligence-mcp-repository-sqlx/src/postgres.rs';

test('historical featured shelf migration stays immutable and a forward migration renames it', () => {
  const up = readText(UP);
  const rename = readText(PREFIX_RENAMES);

  // 0006 was already applied under its historical checksum. Its bytes must
  // stay immutable even after the tables moved to the ai_mcp_ prefix.
  assert.match(up, /CREATE TABLE IF NOT EXISTS mcp_featured_shelf \(/);
  assert.match(up, /CREATE TABLE IF NOT EXISTS mcp_featured_shelf_item \(/);
  assert.match(rename, /ALTER TABLE IF EXISTS mcp_featured_shelf RENAME TO ai_mcp_featured_shelf;/);
  assert.match(rename, /ALTER TABLE IF EXISTS mcp_featured_shelf_item RENAME TO ai_mcp_featured_shelf_item;/);

  // One shelf per (tenant, scope, shelf_code); members unique inside a shelf.
  assert.match(up, /UNIQUE \(tenant_id, scope, shelf_code\)/);
  assert.match(up, /UNIQUE \(featured_id, item_key\)/);

  // The MCP store serves only the MCP scope, and only the two presentations.
  assert.match(up, /CONSTRAINT ck_mcp_featured_shelf_scope CHECK \(scope = 'mcp'\)/);
  assert.match(up, /CHECK \(kind IN \('item', 'collection'\)\)/);
  assert.match(up, /visibility IN \('private', 'organization', 'tenant', 'public'\)/);

  // Locale maps and role grants are JSON containers, not free text.
  assert.match(up, /jsonb_typeof\(title_locales_json\) = 'object'/);
  assert.match(up, /jsonb_typeof\(description_locales_json\) = 'object'/);
  assert.match(up, /jsonb_typeof\(allowed_role_codes_json\) = 'array'/);
  assert.match(up, /jsonb_typeof\(attributes_json\) = 'object'/);

  // Sorted reads and reverse item lookup both have a store index.
  assert.match(up, /idx_mcp_featured_shelf_tenant_scope/);
  assert.match(up, /idx_mcp_featured_shelf_item_featured/);
  assert.match(up, /idx_mcp_featured_shelf_item_key/);

  // The members live in a child table, keyed by the owning shelf id.
  const itemTable = up.slice(up.indexOf('CREATE TABLE IF NOT EXISTS mcp_featured_shelf_item'));
  assert.match(itemTable, /featured_id BIGINT NOT NULL/);
  assert.match(itemTable, /item_key VARCHAR\(128\) NOT NULL/);
  assert.match(itemTable, /install_with_collection BOOLEAN NOT NULL DEFAULT TRUE/);
});

test('featured shelf down migration drops members before the shelf', () => {
  const down = readText(DOWN);
  const itemDrop = down.indexOf('DROP TABLE IF EXISTS mcp_featured_shelf_item;');
  const shelfDrop = down.indexOf('DROP TABLE IF EXISTS mcp_featured_shelf;');
  assert.ok(itemDrop >= 0, 'the down migration drops the item table');
  assert.ok(shelfDrop >= 0, 'the down migration drops the shelf table');
  assert.ok(itemDrop < shelfDrop, 'members are dropped before their shelves');
});

test('featured shelf routes are declared on both surfaces', () => {
  const backendManifest = readText(BACKEND_MANIFEST);
  const appManifest = readText(APP_MANIFEST);
  const backendOpenapi = readText(BACKEND_OPENAPI);
  const appOpenapi = readText(APP_OPENAPI);

  for (const operationId of [
    'featuredShelves.list',
    'featuredShelves.update',
    'featuredShelves.delete',
  ]) {
    const escaped = operationId.replace(/\./g, '\\.');
    assert.match(backendManifest, new RegExp(escaped));
    assert.match(backendOpenapi, new RegExp(`"operationId": "${escaped}"`));
  }

  assert.match(appManifest, /featuredShelves\.list/);
  assert.match(appOpenapi, /"operationId": "featuredShelves\.list"/);

  // The MCP catalog segment, so a composed gateway owns no shared featured path.
  assert.match(backendManifest, /"\/backend\/v3\/api\/mcp\/featured_shelves"/);
  assert.match(backendManifest, /"\/backend\/v3\/api\/mcp\/featured_shelves\/\{scope\}\/\{shelfCode\}"/);
  assert.match(appManifest, /"\/app\/v3\/api\/mcp\/featured_shelves"/);
});

test('repository stores featured shelves in the MCP tables', () => {
  const postgres = readText(POSTGRES);
  for (const fragment of [
    'pub async fn list_featured_shelves(',
    'pub async fn list_featured_shelves_admin(',
    'pub async fn upsert_featured_shelf(',
    'pub async fn delete_featured_shelf(',
    'FROM ai_mcp_featured_shelf',
    'FROM ai_mcp_featured_shelf_item',
    'DELETE FROM ai_mcp_featured_shelf_item',
  ]) {
    assert.ok(postgres.includes(fragment), `${fragment} must be in the store`);
  }
});

test('the MCP admin page embeds featured curation behind a view switcher', () => {
  const page = readText(
    'apps/sdkwork-mcp-pc/packages/sdkwork-mcp-pc-admin/src/pages/AdminServersPage.tsx',
  );
  const copy = readText(
    'apps/sdkwork-mcp-pc/packages/sdkwork-mcp-pc-admin/src/copy/mcpAdminCopy.ts',
  );
  const app = readText('apps/sdkwork-mcp-pc/src/App.tsx');

  // The catalog page mounts the curated view in place …
  assert.match(page, /McpFeaturedPage/);
  assert.match(page, /copy\.servers\.tabs\.catalog/);
  assert.match(page, /copy\.servers\.tabs\.featured/);

  // … with localized switcher copy on both bundles …
  assert.match(copy, /catalog: 'Catalog'/);
  assert.match(copy, /featured: 'Featured'/);
  assert.match(copy, /catalog: 'MCP'/);
  assert.match(copy, /featured: '精选管理'/);

  // … and the standalone featured route stays mounted.
  assert.match(app, /path="\/admin\/featured"/);
});
