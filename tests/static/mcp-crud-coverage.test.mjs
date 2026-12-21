#!/usr/bin/env node

import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');

function readText(relativePath) {
  return fs.readFileSync(path.join(repoRoot, relativePath), 'utf8');
}

const BACKEND_MANIFEST = 'crates/sdkwork-routes-mcp-backend-api/src/http_route_manifest.rs';
const APP_MANIFEST = 'crates/sdkwork-routes-mcp-app-api/src/http_route_manifest.rs';
const BACKEND_OPENAPI = 'apis/backend-api/mcp/mcp-backend-api.openapi.json';
const APP_OPENAPI = 'apis/app-api/mcp/mcp-app-api.openapi.json';
const MATERIALIZER = 'tools/mcp_openapi_materialize.mjs';
const SERVICE_OPS = 'crates/sdkwork-routes-mcp-shared/src/service_ops.rs';
const POSTGRES = 'crates/sdkwork-intelligence-mcp-repository-sqlx/src/postgres.rs';

test('backend exposes read and delete for every MCP capability', () => {
  const manifest = readText(BACKEND_MANIFEST);
  const openapi = readText(BACKEND_OPENAPI);
  const materializer = readText(MATERIALIZER);
  for (const operationId of [
    'categories.retrieve',
    'categories.delete',
    'servers.connectors.retrieve',
    'servers.tools.retrieve',
    'servers.tools.delete',
    'servers.resources.retrieve',
    'servers.resources.delete',
    'servers.prompts.retrieve',
    'servers.prompts.delete',
  ]) {
    assert.match(manifest, new RegExp(operationId.replaceAll('.', '\\.')));
    assert.match(openapi, new RegExp(`"operationId": "${operationId.replaceAll('.', '\\.')}"`));
    assert.match(materializer, new RegExp(operationId.replaceAll('.', '\\.')));
  }
});

test('backend exposes collection reads for tools, resources, and prompts', () => {
  const manifest = readText(BACKEND_MANIFEST);
  const openapi = readText(BACKEND_OPENAPI);
  const materializer = readText(MATERIALIZER);
  const backendLib = readText('crates/sdkwork-routes-mcp-backend-api/src/lib.rs');
  const serviceOps = readText(SERVICE_OPS);
  const operations = [
    ['servers.tools.list', 'list_tools'],
    ['servers.resources.list', 'list_resources'],
    ['servers.prompts.list', 'list_prompts'],
  ];
  for (const [operationId, handler] of operations) {
    assert.match(
      manifest,
      new RegExp(operationId.replaceAll('.', '\\.')),
      `${operationId} must be in the backend route manifest`,
    );
    assert.match(
      openapi,
      new RegExp(`"operationId": "${operationId.replaceAll('.', '\\.')}"`),
      `${operationId} must be in the backend OpenAPI authority`,
    );
    assert.match(materializer, new RegExp(operationId.replaceAll('.', '\\.')));
    assert.match(backendLib, new RegExp(`${handler}_handler`));
    assert.match(serviceOps, new RegExp(`pub async fn ${handler}`));
  }
});

test('app API exposes resource and prompt reads next to tools', () => {
  const manifest = readText(APP_MANIFEST);
  const openapi = readText(APP_OPENAPI);
  const materializer = readText(MATERIALIZER);
  for (const operationId of ['servers.tools.retrieve', 'servers.resources.retrieve', 'servers.prompts.retrieve']) {
    assert.match(manifest, new RegExp(operationId.replaceAll('.', '\\.')));
    assert.match(openapi, new RegExp(`"operationId": "${operationId.replaceAll('.', '\\.')}"`));
    assert.match(materializer, new RegExp(operationId.replaceAll('.', '\\.')));
  }
});

function operationFrom(openapiPath, operationId) {
  const document = JSON.parse(readText(openapiPath));
  for (const item of Object.values(document.paths)) {
    for (const operation of Object.values(item)) {
      if (operation.operationId === operationId) return operation;
    }
  }
  assert.fail(`${operationId} not found in ${openapiPath}`);
}

test('backend tool listing exposes the admin include_disabled switch and the app listing stays enabled-only', () => {
  const materializer = readText(MATERIALIZER);
  const backendLib = readText('crates/sdkwork-routes-mcp-backend-api/src/lib.rs');
  const serviceOps = readText(SERVICE_OPS);
  const postgres = readText(POSTGRES);

  assert.match(materializer, /adminToolListParameters/u);
  assert.match(materializer, /"include_disabled"/u);
  assert.match(backendLib, /McpAdminToolListQuery/u);
  assert.match(serviceOps, /include_disabled: bool/u);
  assert.match(postgres, /ENABLED_TOOL_FILTER/u);
  assert.match(postgres, /fn tool_list_sql\(include_disabled: bool\)/u);

  const adminParameters = operationFrom(BACKEND_OPENAPI, 'servers.tools.list').parameters;
  const adminParam = adminParameters.find((parameter) => parameter.name === 'include_disabled');
  assert.ok(adminParam, 'servers.tools.list must accept include_disabled');
  assert.equal(adminParam.in, 'query');
  assert.equal(adminParam.required, false);
  assert.equal(adminParam.schema.type, 'boolean');
  assert.equal(adminParam.schema.default, false);

  // The app contract is unchanged: the switch is admin-only.
  const appParameters = operationFrom(APP_OPENAPI, 'servers.tools.list').parameters;
  assert.equal(
    appParameters.some((parameter) => parameter.name === 'include_disabled'),
    false,
    'the app-facing tool listing must stay enabled-only',
  );
});

test('backend resource and prompt listings expose the admin include_disabled switch and the app listings stay enabled-only', () => {
  const materializer = readText(MATERIALIZER);
  const backendLib = readText('crates/sdkwork-routes-mcp-backend-api/src/lib.rs');
  const appLib = readText('crates/sdkwork-routes-mcp-app-api/src/lib.rs');
  const serviceOps = readText(SERVICE_OPS);
  const postgres = readText(POSTGRES);

  assert.match(materializer, /adminResourceListParameters/u);
  assert.match(materializer, /adminPromptListParameters/u);
  assert.match(backendLib, /McpAdminResourceListQuery/u);
  assert.match(backendLib, /McpAdminPromptListQuery/u);
  for (const fragment of [
    'pub async fn list_resources',
    'pub async fn list_prompts',
  ]) {
    assert.ok(serviceOps.includes(fragment), `${fragment} must stay in service_ops`);
  }
  assert.match(postgres, /ENABLED_RESOURCE_FILTER/u);
  assert.match(postgres, /ENABLED_PROMPT_FILTER/u);
  assert.match(postgres, /fn resource_list_sql\(include_disabled: bool\)/u);
  assert.match(postgres, /fn prompt_list_sql\(include_disabled: bool\)/u);

  // Both app handlers keep passing the enabled-only flag explicitly.
  assert.equal((appLib.match(/(?:\/\/ The marketplace only lists the \w+ the server serves\.\s*\n\s*)false,/gu) ?? []).length, 3);

  for (const operationId of ['servers.resources.list', 'servers.prompts.list']) {
    const adminParameters = operationFrom(BACKEND_OPENAPI, operationId).parameters;
    const adminParam = adminParameters.find((parameter) => parameter.name === 'include_disabled');
    assert.ok(adminParam, `${operationId} must accept include_disabled`);
    assert.equal(adminParam.in, 'query');
    assert.equal(adminParam.required, false);
    assert.equal(adminParam.schema.type, 'boolean');
    assert.equal(adminParam.schema.default, false);
  }

  // The app contract stays enabled-only: no switch, no inclusive listing.
  for (const operationId of ['servers.resources.list', 'servers.prompts.list']) {
    const appParameters = operationFrom(APP_OPENAPI, operationId).parameters;
    assert.equal(
      appParameters.some((parameter) => parameter.name === 'include_disabled'),
      false,
      `the app-facing ${operationId} listing must stay enabled-only`,
    );
  }
  for (const operationId of ['servers.resources.list', 'servers.prompts.list']) {
    assert.match(
      materializer,
      new RegExp(`"${operationId.replaceAll('.', '\\.')}"[^\\n]*\\.\\.\\.listQueryParameters\\(\\)`, 'u'),
      `${operationId} must keep the unchanged app list parameters`,
    );
  }
});

test('service and repository implement soft delete for category, tool, resource, and prompt', () => {
  const serviceOps = readText(SERVICE_OPS);
  const postgres = readText(POSTGRES);
  for (const symbol of ['delete_category', 'delete_tool', 'delete_resource', 'delete_prompt']) {
    assert.match(serviceOps, new RegExp(`pub async fn ${symbol}`));
    assert.match(postgres, new RegExp(`pub async fn ${symbol}`));
  }
  for (const select of ['CATEGORY_SELECT', 'TOOL_SELECT', 'RESOURCE_SELECT', 'PROMPT_SELECT']) {
    assert.match(postgres, new RegExp(select));
  }
});

test('admin UI exposes delete actions for every MCP capability and category', () => {
  const panel = readText(
    'apps/sdkwork-mcp-pc/packages/sdkwork-mcp-pc-admin/src/components/AdminCapabilityPanel.tsx',
  );
  for (const action of ['deleteAdminTool', 'deleteAdminResource', 'deleteAdminPrompt']) {
    assert.match(panel, new RegExp(action));
  }
  const categories = readText(
    'apps/sdkwork-mcp-pc/packages/sdkwork-mcp-pc-admin/src/pages/AdminCategoriesPage.tsx',
  );
  assert.match(categories, /deleteAdminCategory/);
});
