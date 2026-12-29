#!/usr/bin/env node
/**
 * Generates the MCP connector marketplace catalog seeds from the canonical
 * catalog at `database/catalog/catalog.json`.
 *
 * Outputs (all committed, all regenerated as a unit):
 *   - database/seeds/common/003_mcp_connector_catalog.sql
 *   - database/seeds/locales/zh-CN/002_mcp_connector_catalog_display.sql
 *   - database/seeds/locales/en-US/002_mcp_connector_catalog_display.sql
 *   - database/seeds/seed.manifest.json
 *
 * Identity is derived, never random: seed ids are reserved fixed ranges and
 * every uuid is a deterministic RFC 4122 version 5 shape over
 * `tenant|entry_key|kind|key`. Re-running the generator over unchanged catalog
 * data is byte-stable, so `--check` is a clean drift gate.
 */
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const workspaceRoot = path.resolve(scriptDir, '..');

const CATALOG_RELATIVE_PATH = 'database/catalog/catalog.json';
const SEEDS_RELATIVE_DIR = 'database/seeds';
const I18N_VERSION = '1.6.0';

const TENANT_ID = 100001;
const ORGANIZATION_ID = 0;
const ACTOR_ID = 1;

/**
 * Fixed seed instant. Catalog rows are reference data: their timestamps must be
 * reproducible, so wall-clock time never enters the generated SQL.
 */
const SEED_INSTANT = '2026-11-28T00:00:00+08:00';
const SEED_TIMESTAMP = `TIMESTAMPTZ '${SEED_INSTANT}'`;

/** Reserved seed id bases (DATABASE_SPEC.md section 6.4). */
const ENTRY_ID_BASE = 540000000000000000n;
const SERVER_ID_BASE = 541000000000000000n;
const PROMPT_ID_BASE = 542000000000000000n;
const CATEGORY_ID_BASE = 539000000000000000n;

/**
 * Namespace for the deterministic uuid derivation. The value is arbitrary but
 * frozen: changing it renames every seeded public identifier.
 */
const UUID_NAMESPACE = '8f6a4c2e-5b1d-4f3a-9e7c-0d2b6a4c8e1f';

/**
 * Connector market category (the upstream Chinese label) to the platform
 * category code seeded in `002_agent_catalog.sql` plus the two categories added
 * here. The mapping is recorded in `database/catalog/README.md`.
 */
const CATEGORY_BY_LABEL = new Map([
  ['企业数据', 'enterprise'],
  ['法律合规', 'legal'],
  ['效率工具', 'productivity'],
  ['金融投资', 'finance'],
  ['其他', 'other'],
]);

const CATEGORY_ADDITIONS = [
  { code: 'finance', sortOrder: 17, iconRef: 'LineChart' },
  { code: 'other', sortOrder: 18, iconRef: 'Shapes' },
];

const CATEGORY_DISPLAY = {
  'zh-CN': {
    finance: {
      name: '金融投资',
      description: '股票、债券、基金、行情与财务数据服务。',
    },
    other: {
      name: '其他',
      description: '尚未归入其他类目的 MCP 连接器。',
    },
  },
  'en-US': {
    finance: {
      name: 'Finance & Investment',
      description: 'Equities, fixed income, funds, market quotes, and financial data services.',
    },
    other: {
      name: 'Other',
      description: 'MCP connectors that do not yet fit another category.',
    },
  },
};

/**
 * English display copy. The checked-in catalog carries the upstream Chinese
 * copy (used by the zh-CN locale seed verbatim); the neutral seed and the en-US
 * locale seed use these translations. Product names and the `·` separator are
 * preserved.
 */
const EN_DISPLAY = {
  'qcc-company': {
    name: 'Qichacha · Company Registration',
    vendor: 'Qichacha',
    summary: 'One-stop company registration, equity, and operating data lookup',
    description:
      'Full-spectrum company data covering registration, shareholders, ultimate controllers, outbound investments, operating anomalies, and administrative penalties — built for due diligence, risk control, and marketing lead generation.',
  },
  'qcc-legal': {
    name: 'Qichacha · Legal Data',
    vendor: 'Qichacha',
    summary: 'Statute text and judicial case retrieval with citation verification',
    description:
      'Word-for-word statute text, guiding/public/typical case retrieval, and case-number citation verification for legal opinions and similar-case research.',
  },
  'qcc-tender': {
    name: 'Qichacha · Tenders',
    vendor: 'Qichacha',
    summary: 'Tender notices, award results, and procurement information',
    description:
      'National tender notices, award results, and procurement information for competitor analysis, market research, and sales lead mining.',
  },
  'qcc-document': {
    name: 'Qichacha · Document Parsing',
    vendor: 'Qichacha',
    summary: 'Local files and online links · OCR and structured parsing',
    description:
      'Connect a remote and a local agent with a single OAuth grant: the remote entry parses publicly reachable PDF/image URLs, while the local entry reads files uploaded, pasted, or referenced by path in the conversation, uploads them automatically, and returns Markdown and structured content. The local entry requires Node.js 20+.',
  },
  'pkulaw-legal': {
    name: 'PKULaw · Legal Research',
    vendor: 'PKULaw',
    summary: 'Statute, article, and judicial case retrieval with citation verification',
    description:
      "Integrates PKULaw's statutes and regulations, judicial cases, article recognition, and citation verification. A PKULaw Access Token is required, and some services may need separate activation or purchase.",
  },
  'wind-stock-data': {
    name: 'Wind · Stock Data',
    vendor: 'Wind',
    summary: 'Global equity profiles, quotes, technical indicators, fundamentals, and corporate events',
    description:
      'Integrates Wind stock data services covering company profiles, share capital and shareholders, market quotes, technical indicators, fundamental financials, corporate events, and risk/volatility data. A Wind Key is required, and entitlements follow the activation scope of the Wind account.',
  },
  'legacy-internal': {
    name: 'Internal · Unlisted Connector',
    vendor: 'Internal team',
    summary: 'Unlisted example: published=false keeps this out of the user marketplace',
    description:
      'This entry demonstrates the "unlisted" semantics — installed users keep their connection, but the entry disappears from the catalog for new users after a refresh.',
  },
};

const COMMON_SEED_FILE = 'common/003_mcp_connector_catalog.sql';
const LOCALE_SEED_FILES = {
  'zh-CN': 'locales/zh-CN/002_mcp_connector_catalog_display.sql',
  'en-US': 'locales/en-US/002_mcp_connector_catalog_display.sql',
};
/**
 * Full locale set, in execution order. Only the `002` file is generated here;
 * `001_agent_catalog_display.sql` is hand-authored and is read from disk purely
 * so the locale set checksum covers every file the set declares.
 */
const LOCALE_SET_FILES = {
  'zh-CN': ['locales/zh-CN/001_agent_catalog_display.sql', 'locales/zh-CN/002_mcp_connector_catalog_display.sql'],
  'en-US': ['locales/en-US/001_agent_catalog_display.sql', 'locales/en-US/002_mcp_connector_catalog_display.sql'],
};
const SEED_MANIFEST_FILE = 'seed.manifest.json';

function readCatalog() {
  const absolutePath = path.join(workspaceRoot, CATALOG_RELATIVE_PATH);
  const catalog = JSON.parse(fs.readFileSync(absolutePath, 'utf8').replace(/^\uFEFF/u, ''));
  if (catalog.schemaVersion !== 1) {
    throw new Error(`${CATALOG_RELATIVE_PATH} schemaVersion must be 1 (found ${catalog.schemaVersion})`);
  }
  if (!Array.isArray(catalog.connectors) || catalog.connectors.length === 0) {
    throw new Error(`${CATALOG_RELATIVE_PATH} must declare a non-empty connectors array`);
  }
  return catalog;
}

function uuidBytes(value) {
  const hex = value.replace(/-/gu, '');
  if (hex.length !== 32) throw new Error(`not a uuid: ${value}`);
  return Buffer.from(hex, 'hex');
}

/** RFC 4122 version 5 shape over a frozen namespace and a stable name. */
function deterministicUuid(name) {
  const digest = crypto
    .createHash('sha1')
    .update(uuidBytes(UUID_NAMESPACE))
    .update(Buffer.from(name, 'utf8'))
    .digest()
    .subarray(0, 16);
  digest[6] = (digest[6] & 0x0f) | 0x50;
  digest[8] = (digest[8] & 0x3f) | 0x80;
  const hex = digest.toString('hex');
  return [
    hex.slice(0, 8),
    hex.slice(8, 12),
    hex.slice(12, 16),
    hex.slice(16, 20),
    hex.slice(20, 32),
  ].join('-');
}

function seedUuid(entryKey, kind, key) {
  return deterministicUuid(`${TENANT_ID}|${entryKey}|${kind}|${key}`);
}

function sqlText(value) {
  if (value === null || value === undefined) return 'NULL';
  return `'${String(value).replace(/'/gu, "''")}'`;
}

function sqlJson(value) {
  return `'${JSON.stringify(value).replace(/'/gu, "''")}'::jsonb`;
}

function sqlBoolean(value) {
  return value ? 'TRUE' : 'FALSE';
}

function pad(sequence, width) {
  return String(sequence).padStart(width, '0');
}

function buildModel(catalog) {
  let serverSequence = 0;
  let promptSequence = 0;

  const entries = catalog.connectors.map((connector, index) => {
    const entryKey = connector.id;
    const label = connector.category ?? '其他';
    const categoryCode = CATEGORY_BY_LABEL.get(label);
    if (!categoryCode) {
      throw new Error(`connector ${entryKey}: unmapped catalog category "${label}"`);
    }
    const english = EN_DISPLAY[entryKey];
    if (!english) {
      throw new Error(`connector ${entryKey}: missing English display copy in tools/mcp_catalog_seed.mjs`);
    }
    const chinese = {
      name: connector.name,
      vendor: connector.vendor ?? '',
      summary: connector.summary ?? '',
      description: connector.description ?? '',
    };
    for (const [locale, display] of [['zh-CN', chinese], ['en-US', english]]) {
      if (!display.name || !display.summary || !display.description) {
        throw new Error(`connector ${entryKey}: ${locale} name/summary/description must be non-empty`);
      }
    }

    const servers = (connector.servers ?? []).map((server, serverIndex) => {
      serverSequence += 1;
      return {
        id: (SERVER_ID_BASE + BigInt(serverSequence)).toString(),
        uuid: seedUuid(entryKey, 'server', server.serverKey),
        entryId: (ENTRY_ID_BASE + BigInt(index + 1)).toString(),
        serverKey: server.serverKey,
        serverName: server.serverName,
        url: server.url ?? null,
        command: server.command ?? null,
        args: server.args ?? [],
        transport: server.transport ?? 'streamable-http',
        headers: server.headers ?? {},
        env: server.env ?? {},
        oauthResource: server.oauthResource ?? null,
        oauthTokenEnv: server.oauthTokenEnv ?? null,
        credentialBindings: server.credentialBindings ?? {},
        headerCredentialBindings: server.headerCredentialBindings ?? {},
        sortOrder: serverIndex + 1,
      };
    });

    const prompts = (connector.prompts ?? []).map((prompt, promptIndex) => {
      promptSequence += 1;
      return {
        id: (PROMPT_ID_BASE + BigInt(promptSequence)).toString(),
        uuid: seedUuid(entryKey, 'prompt', `prompt-${pad(promptIndex + 1, 3)}`),
        entryId: (ENTRY_ID_BASE + BigInt(index + 1)).toString(),
        promptKey: `prompt-${pad(promptIndex + 1, 3)}`,
        serverKey: prompt.server ?? null,
        title: prompt.title,
        text: prompt.text,
        sortOrder: promptIndex + 1,
      };
    });

    return {
      id: (ENTRY_ID_BASE + BigInt(index + 1)).toString(),
      uuid: seedUuid(entryKey, 'entry', entryKey),
      entryKey,
      categoryCode,
      iconRef: connector.icon ?? null,
      homepage: connector.homepage ?? null,
      tags: connector.tags ?? [],
      auth: connector.auth ?? {},
      promptVariables: connector.promptVariables ?? [],
      featured: connector.featured === true,
      published: connector.published !== false,
      sortOrder: index + 1,
      zh: chinese,
      en: english,
      servers,
      prompts,
    };
  });

  const categories = CATEGORY_ADDITIONS.map((category, index) => ({
    ...category,
    id: (CATEGORY_ID_BASE + BigInt(17 + index)).toString(),
    uuid: seedUuid(category.code, 'category', category.code),
  }));

  return { entries, categories };
}

function renderCommonSeed(model) {
  const lines = [
    '-- SDKWork MCP connector marketplace catalog: categories, catalog entries, servers, and prompts.',
    '',
    `-- Catalog revision: ${I18N_VERSION}.`,
    '',
    `-- Generated by tools/mcp_catalog_seed.mjs from ${CATALOG_RELATIVE_PATH}.`,
    '-- Do not edit by hand: run `node tools/mcp_catalog_seed.mjs` and commit the result.',
    '',
    'BEGIN;',
    '',
    `SELECT set_config('app.current_tenant_id', '${TENANT_ID}', true);`,
    '',
    `SELECT set_config('app.current_organization_id', '${ORGANIZATION_ID}', true);`,
    '',
    `-- Marketplace categories added by the connector catalog (${model.categories.length}).`,
    '',
  ];

  for (const category of model.categories) {
    lines.push(
      'INSERT INTO ai_mcp_server_category (',
      '  id, uuid, tenant_id, organization_id, category_code, name, description, parent_id,',
      '  sort_order, icon_ref, lifecycle_status, version, created_at, updated_at, created_by, updated_by',
      ') VALUES (',
      `  ${category.id}, '${category.uuid}', ${TENANT_ID}, ${ORGANIZATION_ID},`,
      `  '${category.code}', '${category.code}', NULL, 0, ${category.sortOrder}, '${category.iconRef}', 1, 0,`,
      `  ${SEED_TIMESTAMP}, ${SEED_TIMESTAMP}, ${ACTOR_ID}, ${ACTOR_ID}`,
      ')',
      'ON CONFLICT (tenant_id, organization_id, category_code) DO UPDATE SET',
      '  name = EXCLUDED.name,',
      '  sort_order = EXCLUDED.sort_order,',
      '  icon_ref = EXCLUDED.icon_ref,',
      '  lifecycle_status = EXCLUDED.lifecycle_status,',
      '  updated_at = EXCLUDED.updated_at',
      ';',
      '',
    );
  }

  lines.push(`-- Marketplace catalog entries (${model.entries.length}).`, '');
  for (const entry of model.entries) {
    lines.push(
      'INSERT INTO ai_mcp_catalog_entry (',
      '  id, uuid, tenant_id, organization_id, entry_key, name, vendor, category_code,',
      '  icon_ref, homepage, summary, description, tags_json, auth_json,',
      '  prompt_variables_json, featured, published, sort_order, lifecycle_status, version,',
      '  created_at, updated_at, created_by, updated_by',
      ') VALUES (',
      `  ${entry.id}, '${entry.uuid}', ${TENANT_ID}, ${ORGANIZATION_ID},`,
      `  ${sqlText(entry.entryKey)}, ${sqlText(entry.en.name)}, ${sqlText(entry.en.vendor)}, ${sqlText(entry.categoryCode)},`,
      `  ${sqlText(entry.iconRef)}, ${sqlText(entry.homepage)},`,
      `  ${sqlText(entry.en.summary)},`,
      `  ${sqlText(entry.en.description)},`,
      `  ${sqlJson(entry.tags)}, ${sqlJson(entry.auth)},`,
      `  ${sqlJson(entry.promptVariables)}, ${sqlBoolean(entry.featured)}, ${sqlBoolean(entry.published)}, ${entry.sortOrder}, 1, 0,`,
      `  ${SEED_TIMESTAMP}, ${SEED_TIMESTAMP}, ${ACTOR_ID}, ${ACTOR_ID}`,
      ')',
      'ON CONFLICT (tenant_id, organization_id, entry_key) DO UPDATE SET',
      '  name = EXCLUDED.name,',
      '  vendor = EXCLUDED.vendor,',
      '  category_code = EXCLUDED.category_code,',
      '  icon_ref = EXCLUDED.icon_ref,',
      '  homepage = EXCLUDED.homepage,',
      '  summary = EXCLUDED.summary,',
      '  description = EXCLUDED.description,',
      '  tags_json = EXCLUDED.tags_json,',
      '  auth_json = EXCLUDED.auth_json,',
      '  prompt_variables_json = EXCLUDED.prompt_variables_json,',
      '  featured = EXCLUDED.featured,',
      '  published = EXCLUDED.published,',
      '  sort_order = EXCLUDED.sort_order,',
      '  lifecycle_status = EXCLUDED.lifecycle_status,',
      '  updated_at = EXCLUDED.updated_at',
      ';',
      '',
    );
  }

  const servers = model.entries.flatMap((entry) => entry.servers);
  lines.push(`-- Catalog server endpoints (${servers.length}).`, '');
  for (const server of servers) {
    lines.push(
      'INSERT INTO ai_mcp_catalog_server (',
      '  id, uuid, tenant_id, organization_id, entry_id, server_key, server_name,',
      '  url, command_ref, args_json, transport, headers_json, env_json,',
      '  oauth_resource, oauth_token_env, credential_bindings_json,',
      '  header_credential_bindings_json, sort_order, lifecycle_status, version,',
      '  created_at, updated_at, created_by, updated_by',
      ') VALUES (',
      `  ${server.id}, '${server.uuid}', ${TENANT_ID}, ${ORGANIZATION_ID}, ${server.entryId},`,
      `  ${sqlText(server.serverKey)}, ${sqlText(server.serverName)},`,
      `  ${sqlText(server.url)}, ${sqlText(server.command)}, ${sqlJson(server.args)}, ${sqlText(server.transport)},`,
      `  ${sqlJson(server.headers)}, ${sqlJson(server.env)},`,
      `  ${sqlText(server.oauthResource)}, ${sqlText(server.oauthTokenEnv)},`,
      `  ${sqlJson(server.credentialBindings)}, ${sqlJson(server.headerCredentialBindings)},`,
      `  ${server.sortOrder}, 1, 0,`,
      `  ${SEED_TIMESTAMP}, ${SEED_TIMESTAMP}, ${ACTOR_ID}, ${ACTOR_ID}`,
      ')',
      'ON CONFLICT (tenant_id, entry_id, server_key) DO UPDATE SET',
      '  server_name = EXCLUDED.server_name,',
      '  url = EXCLUDED.url,',
      '  command_ref = EXCLUDED.command_ref,',
      '  args_json = EXCLUDED.args_json,',
      '  transport = EXCLUDED.transport,',
      '  headers_json = EXCLUDED.headers_json,',
      '  env_json = EXCLUDED.env_json,',
      '  oauth_resource = EXCLUDED.oauth_resource,',
      '  oauth_token_env = EXCLUDED.oauth_token_env,',
      '  credential_bindings_json = EXCLUDED.credential_bindings_json,',
      '  header_credential_bindings_json = EXCLUDED.header_credential_bindings_json,',
      '  sort_order = EXCLUDED.sort_order,',
      '  lifecycle_status = EXCLUDED.lifecycle_status,',
      '  updated_at = EXCLUDED.updated_at',
      ';',
      '',
    );
  }

  const prompts = model.entries.flatMap((entry) => entry.prompts);
  lines.push(`-- Catalog prompt templates (${prompts.length}).`, '');
  for (const prompt of prompts) {
    lines.push(
      'INSERT INTO ai_mcp_catalog_prompt (',
      '  id, uuid, tenant_id, organization_id, entry_id, prompt_key, server_key,',
      '  title, text, sort_order, lifecycle_status, version,',
      '  created_at, updated_at, created_by, updated_by',
      ') VALUES (',
      `  ${prompt.id}, '${prompt.uuid}', ${TENANT_ID}, ${ORGANIZATION_ID}, ${prompt.entryId},`,
      `  ${sqlText(prompt.promptKey)}, ${sqlText(prompt.serverKey)},`,
      `  ${sqlText(prompt.title)},`,
      `  ${sqlText(prompt.text)}, ${prompt.sortOrder}, 1, 0,`,
      `  ${SEED_TIMESTAMP}, ${SEED_TIMESTAMP}, ${ACTOR_ID}, ${ACTOR_ID}`,
      ')',
      'ON CONFLICT (tenant_id, entry_id, prompt_key) DO UPDATE SET',
      '  server_key = EXCLUDED.server_key,',
      '  title = EXCLUDED.title,',
      '  text = EXCLUDED.text,',
      '  sort_order = EXCLUDED.sort_order,',
      '  lifecycle_status = EXCLUDED.lifecycle_status,',
      '  updated_at = EXCLUDED.updated_at',
      ';',
      '',
    );
  }

  lines.push('COMMIT;', '');
  return lines.join('\n');
}

function renderLocaleSeed(model, locale) {
  const lines = [
    `-- SDKWork MCP connector marketplace catalog: ${locale} display.`,
    '',
    `-- Catalog revision: ${I18N_VERSION}.`,
    '',
    `-- Generated by tools/mcp_catalog_seed.mjs from ${CATALOG_RELATIVE_PATH}.`,
    '-- Do not edit by hand: run `node tools/mcp_catalog_seed.mjs` and commit the result.',
    '',
    'BEGIN;',
    '',
    `SELECT set_config('app.current_tenant_id', '${TENANT_ID}', true);`,
    '',
    `SELECT set_config('app.current_organization_id', '${ORGANIZATION_ID}', true);`,
    '',
  ];

  for (const category of model.categories) {
    const display = CATEGORY_DISPLAY[locale][category.code];
    lines.push(
      'UPDATE ai_mcp_server_category SET',
      `  name = ${sqlText(display.name)},`,
      `  description = ${sqlText(display.description)},`,
      `  updated_at = ${SEED_TIMESTAMP}`,
      `WHERE tenant_id = ${TENANT_ID} AND organization_id = ${ORGANIZATION_ID} AND category_code = '${category.code}';`,
      '',
    );
  }

  for (const entry of model.entries) {
    const display = entry[locale === 'zh-CN' ? 'zh' : 'en'];
    lines.push(
      'UPDATE ai_mcp_catalog_entry SET',
      `  name = ${sqlText(display.name)},`,
      `  vendor = ${sqlText(display.vendor)},`,
      `  summary = ${sqlText(display.summary)},`,
      `  description = ${sqlText(display.description)},`,
      `  updated_at = ${SEED_TIMESTAMP}`,
      `WHERE tenant_id = ${TENANT_ID} AND organization_id = ${ORGANIZATION_ID} AND entry_key = ${sqlText(entry.entryKey)};`,
      '',
    );
  }

  lines.push('COMMIT;', '');
  return lines.join('\n');
}

function sha256OfBuffers(contents) {
  const hash = crypto.createHash('sha256');
  for (const content of contents) {
    hash.update(Buffer.from(String(content).replaceAll('\r\n', '\n'), 'utf8'));
  }
  return `sha256:${hash.digest('hex')}`;
}

function renderSeedManifest(seedsDir, localeContents) {
  const localeSets = {};
  for (const [locale, file] of Object.entries(LOCALE_SEED_FILES)) {
    const declaredFiles = LOCALE_SET_FILES[locale];
    const contents = declaredFiles.map((declaredFile) => (declaredFile === file
      ? localeContents[locale]
      : fs.readFileSync(path.join(seedsDir, declaredFile), 'utf8')));
    localeSets[locale] = {
      version: I18N_VERSION,
      required: true,
      checksum: sha256OfBuffers(contents),
      files: declaredFiles,
    };
  }

  const manifest = {
    schemaVersion: 1,
    kind: 'sdkwork.database.seed',
    i18nVersion: I18N_VERSION,
    defaultLocale: 'zh-CN',
    fallbackLocale: 'zh-CN',
    supportedLocales: ['zh-CN', 'en-US', 'ja-JP', 'de-DE', 'fr-FR', 'ru-RU', 'ko-KR'],
    activeLocales: ['zh-CN', 'en-US'],
    localeSets,
    profiles: {
      minimal: {
        common: [],
        locales: {
          'zh-CN': [],
        },
      },
      standard: {
        common: ['001_bootstrap.sql', '002_agent_catalog.sql', '003_mcp_connector_catalog.sql'],
        locales: {
          'zh-CN': ['001_agent_catalog_display.sql', '002_mcp_connector_catalog_display.sql'],
          'en-US': ['001_agent_catalog_display.sql', '002_mcp_connector_catalog_display.sql'],
        },
      },
    },
  };

  return `${JSON.stringify(manifest, null, 2)}\n`;
}

function render(catalog) {
  const seedsDir = path.join(workspaceRoot, SEEDS_RELATIVE_DIR);
  const model = buildModel(catalog);
  const localeContents = {};
  for (const locale of Object.keys(LOCALE_SEED_FILES)) {
    localeContents[locale] = renderLocaleSeed(model, locale);
  }

  const outputs = new Map();
  outputs.set(COMMON_SEED_FILE, renderCommonSeed(model));
  for (const [locale, file] of Object.entries(LOCALE_SEED_FILES)) {
    outputs.set(file, localeContents[locale]);
  }
  outputs.set(SEED_MANIFEST_FILE, renderSeedManifest(seedsDir, localeContents));

  const servers = model.entries.reduce((total, entry) => total + entry.servers.length, 0);
  const prompts = model.entries.reduce((total, entry) => total + entry.prompts.length, 0);
  return {
    outputs,
    summary: {
      entries: model.entries.length,
      servers,
      prompts,
      categories: model.categories.length,
      published: model.entries.filter((entry) => entry.published).length,
    },
  };
}

function describeDrift(relativePath, expected, actual) {
  const expectedLines = expected.split('\n');
  const actualLines = actual.split('\n');
  const limit = Math.max(expectedLines.length, actualLines.length);
  let firstDifference = -1;
  let differentLines = 0;
  for (let index = 0; index < limit; index += 1) {
    if (expectedLines[index] !== actualLines[index]) {
      differentLines += 1;
      if (firstDifference < 0) firstDifference = index + 1;
    }
  }
  if (firstDifference < 0) {
    return `  ${relativePath}: identical`;
  }
  return `  ${relativePath}: ${differentLines} differing line(s), first at line ${firstDifference}`;
}

function main() {
  const check = process.argv.includes('--check');
  const { outputs, summary } = render(readCatalog());
  const seedsDir = path.join(workspaceRoot, SEEDS_RELATIVE_DIR);

  if (check) {
    const drifted = [];
    for (const [relativePath, content] of outputs) {
      const absolutePath = path.join(seedsDir, relativePath);
      if (!fs.existsSync(absolutePath)) {
        drifted.push(`  ${relativePath}: missing`);
        continue;
      }
      const actual = fs.readFileSync(absolutePath, 'utf8');
      if (actual !== content) {
        drifted.push(describeDrift(relativePath, content, actual));
      }
    }
    if (drifted.length > 0) {
      process.stderr.write(
        `[mcp_catalog_seed] generated seeds drifted from ${CATALOG_RELATIVE_PATH}:\n${drifted.join('\n')}\n`
        + 'Run `node tools/mcp_catalog_seed.mjs` and commit the regenerated files.\n',
      );
      process.exit(1);
    }
    process.stdout.write(
      `[mcp_catalog_seed] check passed: ${outputs.size} generated files match ${CATALOG_RELATIVE_PATH}`
      + ` (entries=${summary.entries}, servers=${summary.servers}, prompts=${summary.prompts},`
      + ` categories=${summary.categories}, i18n=${I18N_VERSION})\n`,
    );
    return;
  }

  for (const [relativePath, content] of outputs) {
    const absolutePath = path.join(seedsDir, relativePath);
    fs.mkdirSync(path.dirname(absolutePath), { recursive: true });
    fs.writeFileSync(absolutePath, content, 'utf8');
  }
  process.stdout.write(
    `[mcp_catalog_seed] wrote ${outputs.size} files: entries=${summary.entries}, servers=${summary.servers},`
    + ` prompts=${summary.prompts} (published=${summary.published}), categories=${summary.categories},`
    + ` i18n=${I18N_VERSION}\n`,
  );
}

main();
