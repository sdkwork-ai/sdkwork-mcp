import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');

const ACTIVE_TABLES = [
  'ai_mcp_server_category',
  'ai_mcp_server',
  'ai_mcp_connector',
  'ai_mcp_tool',
  'ai_mcp_resource',
  'ai_mcp_prompt',
  'ai_mcp_invocation_log',
  'ai_mcp_catalog_entry',
  'ai_mcp_catalog_server',
  'ai_mcp_catalog_prompt',
  'ai_mcp_visibility_policy',
  'ai_mcp_visibility_grant',
  'ai_mcp_featured_shelf',
  'ai_mcp_featured_shelf_item',
];

function readText(relativePath) {
  return fs.readFileSync(path.join(repoRoot, relativePath), 'utf8');
}

function readJson(relativePath) {
  return JSON.parse(readText(relativePath).replace(/^\uFEFF/, ''));
}

test('baseline DDL declares exactly fourteen active ai_mcp_ tables', () => {
  const ddl = readText('database/ddl/baseline/postgres/0001_mcp_baseline.sql');
  const matches = [...ddl.matchAll(/CREATE TABLE IF NOT EXISTS (ai_mcp_\w+)/g)].map((match) => match[1]);
  assert.deepEqual(matches.sort(), [...ACTIVE_TABLES].sort());
});

test('table registry active tables match baseline DDL', () => {
  const registry = readJson('database/contract/table-registry.json');
  const active = registry.tables
    .filter((entry) => entry.lifecycle_status === 'active')
    .map((entry) => entry.table_name)
    .sort();
  assert.deepEqual(active, [...ACTIVE_TABLES].sort());
});

test('catalog entry natural key is organization-scoped in baseline and forward migration', () => {
  const ddl = readText('database/ddl/baseline/postgres/0001_mcp_baseline.sql');
  const migration = readText(
    'database/migrations/postgres/0015_mcp_catalog_entry_organization_scope_key.up.sql',
  );
  const entity = ddl.slice(
    ddl.indexOf('CREATE TABLE IF NOT EXISTS ai_mcp_catalog_entry'),
    ddl.indexOf('CREATE TABLE IF NOT EXISTS ai_mcp_catalog_server'),
  );
  assert.match(
    entity,
    /CONSTRAINT uk_ai_mcp_catalog_entry_tenant_org_key\s+UNIQUE \(tenant_id, organization_id, entry_key\)/,
  );
  assert.doesNotMatch(entity, /UNIQUE \(tenant_id, entry_key\)/);
  assert.match(migration, /DROP CONSTRAINT IF EXISTS ai_mcp_catalog_entry_tenant_id_entry_key/);
  assert.match(migration, /ADD CONSTRAINT uk_ai_mcp_catalog_entry_tenant_org_key\s+UNIQUE \(tenant_id, organization_id, entry_key\)/);
});

test('mcp-database.schema.yaml matches active tables', () => {
  const schemaYaml = readText('specs/mcp-database.schema.yaml');
  for (const table of ACTIVE_TABLES) {
    assert.match(schemaYaml, new RegExp(`- ${table}\\b`));
  }
});

test('database contract schema.yaml lists active tables', () => {
  const contract = readText('database/contract/schema.yaml');
  for (const table of ACTIVE_TABLES) {
    assert.match(contract, new RegExp(`name:\\s*${table}\\b`));
  }
});

test('shared route crate is wired into workspace members', () => {
  const cargo = readText('Cargo.toml');
  assert.match(cargo, /"crates\/sdkwork-routes-mcp-shared"/);
  assert.match(cargo, /sdkwork-routes-mcp-shared = \{ path = "crates\/sdkwork-routes-mcp-shared" \}/);
});

test('app and backend route crates depend on shared service ops', () => {
  for (const crate of ['sdkwork-routes-mcp-app-api', 'sdkwork-routes-mcp-backend-api']) {
    const manifest = readText(`crates/${crate}/Cargo.toml`);
    assert.match(manifest, /sdkwork-routes-mcp-shared/);
    const handlers = readText(`crates/${crate}/src/handlers.rs`);
    assert.match(handlers, /sdkwork_routes_mcp_shared::/);
    assert.match(handlers, /finish_api_json/);
  }
});
