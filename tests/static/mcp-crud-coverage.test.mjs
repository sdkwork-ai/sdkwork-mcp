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
    'mcpAdmin.getCategory',
    'mcpAdmin.deleteCategory',
    'mcpAdmin.getConnector',
    'mcpAdmin.getTool',
    'mcpAdmin.deleteTool',
    'mcpAdmin.getResource',
    'mcpAdmin.deleteResource',
    'mcpAdmin.getPrompt',
    'mcpAdmin.deletePrompt',
  ]) {
    assert.match(manifest, new RegExp(operationId.replace('.', '\\.')));
    assert.match(openapi, new RegExp(`"operationId": "${operationId.replace('.', '\\.')}"`));
    assert.match(materializer, new RegExp(operationId.replace('.', '\\.')));
  }
});

test('backend exposes collection reads for tools, resources, and prompts', () => {
  const manifest = readText(BACKEND_MANIFEST);
  const openapi = readText(BACKEND_OPENAPI);
  const materializer = readText(MATERIALIZER);
  const backendLib = readText('crates/sdkwork-routes-mcp-backend-api/src/lib.rs');
  const serviceOps = readText(SERVICE_OPS);
  const operations = [
    ['mcpAdmin.listTools', 'list_tools'],
    ['mcpAdmin.listResources', 'list_resources'],
    ['mcpAdmin.listPrompts', 'list_prompts'],
  ];
  for (const [operationId, handler] of operations) {
    assert.match(
      manifest,
      new RegExp(operationId.replace('.', '\\.')),
      `${operationId} must be in the backend route manifest`,
    );
    assert.match(
      openapi,
      new RegExp(`"operationId": "${operationId.replace('.', '\\.')}"`),
      `${operationId} must be in the backend OpenAPI authority`,
    );
    assert.match(materializer, new RegExp(operationId.replace('.', '\\.')));
    assert.match(backendLib, new RegExp(`${handler}_handler`));
    assert.match(serviceOps, new RegExp(`pub async fn ${handler}`));
  }
});

test('app API exposes resource and prompt reads next to tools', () => {
  const manifest = readText(APP_MANIFEST);
  const openapi = readText(APP_OPENAPI);
  const materializer = readText(MATERIALIZER);
  for (const operationId of ['mcp.getTool', 'mcp.getResource', 'mcp.getPrompt']) {
    assert.match(manifest, new RegExp(operationId.replace('.', '\\.')));
    assert.match(openapi, new RegExp(`"operationId": "${operationId.replace('.', '\\.')}"`));
    assert.match(materializer, new RegExp(operationId.replace('.', '\\.')));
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

  const adminParameters = operationFrom(BACKEND_OPENAPI, 'mcpAdmin.listTools').parameters;
  const adminParam = adminParameters.find((parameter) => parameter.name === 'include_disabled');
  assert.ok(adminParam, 'mcpAdmin.listTools must accept include_disabled');
  assert.equal(adminParam.in, 'query');
  assert.equal(adminParam.required, false);
  assert.equal(adminParam.schema.type, 'boolean');
  assert.equal(adminParam.schema.default, false);

  // The app contract is unchanged: the switch is admin-only.
  const appParameters = operationFrom(APP_OPENAPI, 'mcp.listTools').parameters;
  assert.equal(
    appParameters.some((parameter) => parameter.name === 'include_disabled'),
    false,
    'the app-facing tool listing must stay enabled-only',
  );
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
