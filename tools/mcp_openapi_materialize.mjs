#!/usr/bin/env node
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import {
  sdkWorkEnvelopeComponentSchemas,
  typedSdkWorkResourceResponse,
} from "../../sdkwork-specs/tools/lib/openapi-envelope-schemas.mjs";

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const workspaceRoot = path.resolve(scriptDir, "..");
const OWNER = "sdkwork-mcp";
const DOMAIN = "intelligence";
const TAG = "mcp";

/**
 * Catalog media reference patterns (`DRIVE_SPEC.md` §18 / `API_SPEC.md` §13):
 * a canonical sdkwork-drive node URI or an http(s) URL. The cover may be empty
 * ("no cover"); a screenshot entry may not.
 */
const SCREENSHOT_REF_PATTERN = "^(drive://spaces/[^/]+/nodes/[^/]+|https?://\\S+)$";
const COVER_REF_PATTERN = "^(|drive://spaces/[^/]+/nodes/[^/]+|https?://\\S+)$";

/** Lifecycle values a read can carry; `deleted` marks soft-deleted rows the admin surface never lists. */
const LIFECYCLE_STATUSES = ["draft", "active", "disabled", "archived", "deleted"];

/** Lifecycle values a write may set; `deleted` is reachable only through the delete operation. */
const WRITABLE_LIFECYCLE_STATUSES = ["draft", "active", "disabled", "archived"];

function lifecycleStatusProperty(writable) {
  return {
    type: "string",
    enum: writable ? WRITABLE_LIFECYCLE_STATUSES : LIFECYCLE_STATUSES,
  };
}

/** Single cover image reference of an MCP server. */
function coverRefProperty(description) {
  return {
    type: "string",
    maxLength: 512,
    pattern: COVER_REF_PATTERN,
    description,
  };
}

/** Bounded screenshot gallery of an MCP server. */
function screenshotRefsProperty(description, defaultValue) {
  return {
    type: "array",
    maxItems: 8,
    items: { type: "string", maxLength: 512, pattern: SCREENSHOT_REF_PATTERN },
    ...(defaultValue === undefined ? {} : { default: defaultValue }),
    description,
  };
}

/**
 * Wire shapes of the shared `sdkwork-featured-contract` records.
 *
 * The contract is camelCase on the wire (`shelfCode`, `itemKey`, …), so the
 * schemas below are the source the generated SDK types come from. The Admin
 * projection adds the two governance columns the shared consumer record does
 * not carry.
 */
const featuredShelfItemProperties = {
  itemKey: {
    type: "string",
    description: "The owning catalog's key for the record: an MCP `serverKey`.",
  },
  sortOrder: {
    type: "integer",
    description: "Curation order inside the shelf; lower sorts first.",
  },
  installWithCollection: {
    type: "boolean",
    description: "Whether a one-click collection install includes this member.",
  },
  displayName: {
    type: "string",
    nullable: true,
    description: "Optional copy that overrides the record's own name on this shelf.",
  },
  displayDescription: {
    type: "string",
    nullable: true,
    description: "Optional copy that overrides the record's own description on this shelf.",
  },
};

const featuredShelfProperties = {
  id: { type: "string" },
  uuid: { type: "string" },
  shelfCode: {
    type: "string",
    description: "Stable shelf handle, unique per scope.",
  },
  scope: {
    type: "string",
    enum: ["mcp"],
    description: "The catalog this shelf curates; the MCP store serves `mcp`.",
  },
  kind: {
    type: "string",
    enum: ["item", "collection"],
    description: "`item` holds exactly one member; `collection` holds at least one.",
  },
  title: { type: "string" },
  description: { type: "string", nullable: true },
  titleLocales: {
    type: "object",
    additionalProperties: { type: "string" },
  },
  descriptionLocales: {
    type: "object",
    additionalProperties: { type: "string" },
  },
  artworkUrl: { type: "string", nullable: true },
  sortOrder: { type: "integer" },
  items: {
    type: "array",
    items: { $ref: "#/components/schemas/FeaturedShelfItemRecord" },
    description: "The shelf's members, in curation order.",
  },
};

const domainSchemas = {
  McpServerCategoryRecord: {
    type: "object",
    additionalProperties: true,
    required: ["id", "uuid", "category_code", "name", "lifecycle_status"],
    properties: {
      id: {
        type: "string",
        format: "int64",
        pattern: "^[0-9]+$",
        "x-sdkwork-int64-string": true,
      },
      uuid: { type: "string" },
      category_code: { type: "string" },
      name: { type: "string" },
      description: { type: "string", nullable: true },
      parent_id: {
        type: "string",
        format: "int64",
        pattern: "^[0-9]+$",
        "x-sdkwork-int64-string": true,
      },
      sort_order: { type: "integer" },
      icon_ref: { type: "string", nullable: true },
      tags: {
        type: "array",
        items: { type: "string" },
        description: "Free-form taxonomy tags used for filtering and display.",
      },
      attributes: {
        type: "object",
        additionalProperties: { type: "string" },
        description: "Free-form category attributes keyed by operator-defined names.",
      },
      lifecycle_status: lifecycleStatusProperty(false),
    },
  },
  McpServerRecord: {
    type: "object",
    additionalProperties: true,
    required: [
      "id",
      "uuid",
      "server_key",
      "name",
      "transport",
      "visibility",
      "data_scope",
      "health_status",
      "lifecycle_status",
      "allowed_role_codes",
    ],
    properties: {
      id: int64String(),
      uuid: { type: "string" },
      server_key: { type: "string" },
      name: { type: "string" },
      description: { type: "string", nullable: true },
      category_id: { ...int64String(), nullable: true },
      category_code: { type: "string", nullable: true },
      transport: { type: "string" },
      visibility: { type: "string" },
      data_scope: { type: "string" },
      health_status: { type: "string" },
      lifecycle_status: lifecycleStatusProperty(false),
      tags: { type: "array", items: { type: "string" } },
      allowed_role_codes: {
        type: "array",
        items: { type: "string", pattern: "^[a-z][a-z0-9_.-]{0,127}$" },
        default: [],
        description:
          "IAM role codes allowed to see and use this server. An empty list means every role (the default).",
      },
      icon_ref: {
        type: "string",
        nullable: true,
        description: "Canonical sdkwork-drive node reference.",
        pattern: "^drive://spaces/[^/]+/nodes/[^/]+$",
      },
      cover_ref: coverRefProperty(
        "Catalog cover image: canonical sdkwork-drive node reference or an http(s) URL; empty when unset.",
      ),
      screenshot_refs: screenshotRefsProperty(
        "Up to eight screenshot references rendered like an app store gallery.",
        [],
      ),
    },
  },
  McpConnectorRecord: {
    type: "object",
    additionalProperties: true,
    required: [
      "id",
      "uuid",
      "server_id",
      "connector_key",
      "transport",
      "publish_status",
      "lifecycle_status",
    ],
    properties: {
      id: int64String(),
      uuid: { type: "string" },
      server_id: int64String(),
      connector_key: { type: "string" },
      transport: { type: "string" },
      publish_status: { type: "string" },
      lifecycle_status: lifecycleStatusProperty(false),
      endpoint_url: { type: "string", nullable: true },
    },
  },
  McpToolRecord: {
    type: "object",
    additionalProperties: true,
    required: [
      "id",
      "uuid",
      "server_id",
      "connector_id",
      "tool_key",
      "name",
      "enabled",
      "lifecycle_status",
    ],
    properties: {
      id: int64String(),
      uuid: { type: "string" },
      server_id: int64String(),
      connector_id: int64String(),
      tool_key: { type: "string" },
      name: { type: "string" },
      description: { type: "string", nullable: true },
      enabled: { type: "boolean" },
      lifecycle_status: lifecycleStatusProperty(false),
      risk_level: { type: "string" },
      requires_approval: { type: "boolean" },
    },
  },
  McpResourceRecord: {
    type: "object",
    additionalProperties: true,
    required: [
      "id",
      "uuid",
      "server_id",
      "connector_id",
      "resource_key",
      "uri",
      "name",
      "enabled",
      "lifecycle_status",
    ],
    properties: {
      id: int64String(),
      uuid: { type: "string" },
      server_id: int64String(),
      connector_id: int64String(),
      resource_key: { type: "string" },
      uri: { type: "string" },
      name: { type: "string" },
      enabled: { type: "boolean" },
      lifecycle_status: lifecycleStatusProperty(false),
    },
  },
  McpPromptRecord: {
    type: "object",
    additionalProperties: true,
    required: [
      "id",
      "uuid",
      "server_id",
      "connector_id",
      "prompt_key",
      "name",
      "enabled",
      "lifecycle_status",
    ],
    properties: {
      id: int64String(),
      uuid: { type: "string" },
      server_id: int64String(),
      connector_id: int64String(),
      prompt_key: { type: "string" },
      name: { type: "string" },
      enabled: { type: "boolean" },
      lifecycle_status: lifecycleStatusProperty(false),
    },
  },
  McpCatalogEntryRecord: {
    type: "object",
    additionalProperties: true,
    required: [
      "id",
      "uuid",
      "entry_key",
      "name",
      "published",
      "lifecycle_status",
      "servers",
      "prompts",
    ],
    properties: {
      id: {
        type: "string",
        format: "int64",
        pattern: "^[0-9]+$",
        "x-sdkwork-int64-string": true,
      },
      uuid: { type: "string" },
      tenant_id: {
        type: "string",
        format: "int64",
        pattern: "^[0-9]+$",
        "x-sdkwork-int64-string": true,
      },
      organization_id: {
        type: "string",
        format: "int64",
        pattern: "^[0-9]+$",
        "x-sdkwork-int64-string": true,
      },
      entry_key: {
        type: "string",
        description: "Stable marketplace key, unique inside the tenant.",
      },
      name: { type: "string" },
      vendor: {
        type: "string",
        description: "Connector vendor; empty when the entry is first-party.",
      },
      category_code: {
        type: "string",
        nullable: true,
        description: "Shared category code from the `ai_mcp_server_category` registry.",
      },
      category_name: {
        type: "string",
        nullable: true,
        description: "Display name of `category_code` resolved from that registry.",
      },
      icon_ref: {
        type: "string",
        nullable: true,
        description: "Canonical sdkwork-drive node reference.",
      },
      homepage: { type: "string", nullable: true },
      summary: { type: "string", nullable: true },
      description: { type: "string", nullable: true },
      tags: { type: "array", items: { type: "string" } },
      auth: {
        type: "object",
        additionalProperties: true,
        description:
          "Auth requirements passed through verbatim from `auth_json`; the client validates the shape it knows.",
      },
      prompt_variables: {
        type: "array",
        items: { type: "object", additionalProperties: true },
        description:
          "Prompt variable definitions passed through verbatim from `prompt_variables_json`.",
      },
      featured: { type: "boolean" },
      published: {
        type: "boolean",
        description: "Whether the entry is part of the published marketplace catalog.",
      },
      sort_order: { type: "integer" },
      lifecycle_status: lifecycleStatusProperty(false),
      version: {
        type: "string",
        format: "int64",
        pattern: "^[0-9]+$",
        "x-sdkwork-int64-string": true,
      },
      created_at: { type: "string", format: "date-time" },
      updated_at: { type: "string", format: "date-time" },
      created_by: {
        type: "string",
        format: "int64",
        pattern: "^[0-9]+$",
        "x-sdkwork-int64-string": true,
      },
      updated_by: {
        type: "string",
        format: "int64",
        pattern: "^[0-9]+$",
        "x-sdkwork-int64-string": true,
      },
      servers: {
        type: "array",
        items: { $ref: "#/components/schemas/McpCatalogServerRecord" },
        description: "MCP server mounts of this entry, ordered by `sort_order, server_key`.",
      },
      prompts: {
        type: "array",
        items: { $ref: "#/components/schemas/McpCatalogPromptRecord" },
        description: "Guided prompts of this entry, ordered by `sort_order, prompt_key`.",
      },
    },
  },
  McpCatalogServerRecord: {
    type: "object",
    additionalProperties: true,
    required: [
      "server_key",
      "server_name",
      "transport",
      "headers",
      "env",
      "credential_bindings",
      "header_credential_bindings",
      "sort_order",
    ],
    properties: {
      server_key: { type: "string" },
      server_name: { type: "string" },
      url: {
        type: "string",
        nullable: true,
        description: "Remote endpoint; absent for a `stdio` mount.",
      },
      transport: { type: "string" },
      command: {
        type: "string",
        nullable: true,
        description: "Launch command of a `stdio` mount, from `command_ref`; absent for a remote mount.",
      },
      args: {
        type: "array",
        items: {},
        description:
          "Launch arguments of a `stdio` mount passed through verbatim from `args_json`; an empty array for a remote mount.",
      },
      headers: {
        type: "object",
        additionalProperties: true,
        description: "Static headers passed through verbatim from `headers_json`.",
      },
      env: {
        type: "object",
        additionalProperties: true,
        description: "Static environment passed through verbatim from `env_json`.",
      },
      oauth_resource: { type: "string", nullable: true },
      oauth_token_env: { type: "string", nullable: true },
      credential_bindings: {
        type: "object",
        additionalProperties: true,
        description:
          "Credential bindings passed through verbatim from `credential_bindings_json`.",
      },
      header_credential_bindings: {
        type: "object",
        additionalProperties: true,
        description:
          "Header credential bindings passed through verbatim from `header_credential_bindings_json`.",
      },
      sort_order: { type: "integer" },
    },
  },
  McpCatalogPromptRecord: {
    type: "object",
    additionalProperties: true,
    required: ["prompt_key", "title", "text", "sort_order"],
    properties: {
      prompt_key: { type: "string" },
      server_key: {
        type: "string",
        nullable: true,
        description: "Server mount the prompt targets; absent when it targets the entry itself.",
      },
      title: { type: "string" },
      text: { type: "string" },
      sort_order: { type: "integer" },
    },
  },
  McpInvocationRecord: {
    type: "object",
    additionalProperties: true,
    required: ["id", "uuid", "server_id", "invocation_kind", "target_key", "status", "invoked_at"],
    properties: {
      id: int64String(),
      uuid: { type: "string" },
      server_id: int64String(),
      invocation_kind: { type: "string" },
      target_key: { type: "string" },
      request_id: { type: "string", nullable: true },
      trace_id: { type: "string", nullable: true },
      idempotency_key: { type: "string", nullable: true },
      status: { type: "string" },
      invoked_at: { type: "string", format: "date-time" },
    },
  },
  AppendMcpInvocationCommand: {
    type: "object",
    additionalProperties: true,
    required: ["server_id", "invocation_kind", "target_key"],
    properties: {
      server_id: int64String(),
      connector_id: { ...int64String(), nullable: true },
      invocation_kind: { type: "string", enum: ["tool", "resource", "prompt"] },
      target_key: { type: "string" },
      request_id: { type: "string" },
      trace_id: { type: "string" },
      idempotency_key: { type: "string", maxLength: 200 },
      request_json: { type: "string" },
      response_json: { type: "string" },
      status: { type: "string", maxLength: 32 },
      error_message: { type: "string" },
      duration_ms: { type: "integer" },
    },
  },
  CreateMcpServerCommand: {
    type: "object",
    additionalProperties: true,
    required: ["server_key", "name", "transport"],
    properties: {
      server_key: { type: "string" },
      name: { type: "string" },
      description: { type: "string" },
      transport: { type: "string" },
      visibility: { type: "string" },
      category_id: int64String(),
      category_code: { type: "string" },
      tags: { type: "array", items: { type: "string" } },
      allowed_role_codes: {
        type: "array",
        items: { type: "string", pattern: "^[a-z][a-z0-9_.-]{0,127}$" },
        default: [],
        description:
          "IAM role codes allowed to see and use this server. An empty list means every role (the default).",
      },
      icon_ref: { type: "string", pattern: "^drive://spaces/[^/]+/nodes/[^/]+$" },
      cover_ref: coverRefProperty(
        "Catalog cover image: canonical sdkwork-drive node reference or an http(s) URL; omitted or empty means no cover.",
      ),
      screenshot_refs: screenshotRefsProperty(
        "Screenshot references rendered like an app store gallery; at most eight.",
        [],
      ),
    },
  },
  UpdateMcpServerCommand: {
    type: "object",
    additionalProperties: true,
    properties: {
      name: { type: "string" },
      description: { type: "string" },
      transport: { type: "string" },
      visibility: { type: "string" },
      category_id: int64String(),
      category_code: { type: "string" },
      tags: { type: "array", items: { type: "string" } },
      allowed_role_codes: {
        type: "array",
        items: { type: "string", pattern: "^[a-z][a-z0-9_.-]{0,127}$" },
        description:
          "Full replacement role-code list. Omitted leaves the assignment unchanged; an empty list means every role.",
      },
      icon_ref: { type: "string", pattern: "^drive://spaces/[^/]+/nodes/[^/]+$" },
      cover_ref: coverRefProperty(
        "Omitted leaves the stored cover unchanged; an empty string clears it.",
      ),
      screenshot_refs: screenshotRefsProperty(
        "Full replacement gallery: omitted leaves the screenshots unchanged; an empty array clears them.",
      ),
      lifecycle_status: lifecycleStatusProperty(true),
    },
  },
  UpsertMcpServerCategoryCommand: {
    type: "object",
    additionalProperties: true,
    required: ["category_code", "name"],
    properties: {
      category_code: { type: "string" },
      name: { type: "string" },
      description: { type: "string" },
      parent_id: {
        type: "string",
        format: "int64",
        pattern: "^[0-9]+$",
        "x-sdkwork-int64-string": true,
      },
      sort_order: { type: "integer" },
      icon_ref: { type: "string", pattern: "^drive://spaces/[^/]+/nodes/[^/]+$" },
      tags: { type: "array", items: { type: "string" } },
      attributes: { type: "object", additionalProperties: { type: "string" } },
      lifecycle_status: lifecycleStatusProperty(true),
    },
  },
  UpdateMcpServerCategoryCommand: {
    type: "object",
    additionalProperties: true,
    properties: {
      name: { type: "string" },
      description: { type: ["string", "null"] },
      parent_id: {
        type: "string",
        format: "int64",
        pattern: "^[0-9]+$",
        "x-sdkwork-int64-string": true,
      },
      sort_order: { type: "integer" },
      icon_ref: { type: ["string", "null"], pattern: "^drive://spaces/[^/]+/nodes/[^/]+$" },
      tags: { type: "array", items: { type: "string" } },
      attributes: { type: "object", additionalProperties: { type: "string" } },
      lifecycle_status: lifecycleStatusProperty(true),
    },
  },
  MoveMcpServerCategoryCommand: {
    type: "object",
    additionalProperties: true,
    required: ["direction"],
    properties: {
      direction: {
        type: "string",
        enum: ["up", "down"],
        description: "Sibling the category swaps places with.",
      },
    },
  },
  SetMcpServersStatusCommand: {
    type: "object",
    additionalProperties: false,
    required: ["lifecycle_status"],
    properties: {
      lifecycle_status: {
        type: "string",
        enum: ["active", "disabled"],
        description:
          "Target status: `active` enables every disabled server of the tenant, `disabled` disables every active one. The source status is derived from the target; drafts and archived rows never move.",
      },
      category_code: {
        type: "string",
        maxLength: 128,
        description: "Optional category narrowing; omitted flips the whole tenant.",
      },
    },
  },
  SetMcpCategoriesStatusCommand: {
    type: "object",
    additionalProperties: false,
    required: ["lifecycle_status"],
    properties: {
      lifecycle_status: {
        type: "string",
        enum: ["active", "disabled"],
        description:
          "Target status for every category of the caller's tenant; `active` enables every disabled category, `disabled` disables every active one.",
      },
    },
  },
  McpBulkSetStatusResult: {
    type: "object",
    additionalProperties: false,
    required: ["updated_count", "source_status", "target_status"],
    properties: {
      updated_count: {
        type: "integer",
        description:
          "Rows moved by the flip; `0` when nothing sat at the source status (the command is idempotent).",
      },
      source_status: lifecycleStatusProperty(false),
      target_status: lifecycleStatusProperty(false),
    },
  },
  UpsertMcpConnectorCommand: {
    type: "object",
    additionalProperties: true,
    required: ["connector_key", "transport"],
    properties: {
      connector_key: { type: "string" },
      transport: { type: "string" },
      endpoint_url: { type: "string" },
      command_ref: { type: "string" },
      args_json: { type: "string" },
      env_schema_json: { type: "string" },
      auth_type: { type: "string" },
      secret_ref: { type: "string" },
      timeout_ms: { type: "integer" },
      retry_policy_json: { type: "string" },
      publish_status: { type: "string" },
      lifecycle_status: lifecycleStatusProperty(true),
    },
  },
  CreateOwnMcpServerCommand: {
    type: "object",
    additionalProperties: true,
    required: ["server_key", "name", "transport"],
    properties: {
      server_key: { type: "string" },
      name: { type: "string" },
      description: { type: "string" },
      transport: { type: "string" },
      category_id: int64String(),
      category_code: { type: "string" },
      tags: { type: "array", items: { type: "string" } },
      icon_ref: { type: "string", pattern: "^drive://spaces/[^/]+/nodes/[^/]+$" },
      cover_ref: coverRefProperty(
        "Catalog cover image: canonical sdkwork-drive node reference or an http(s) URL; omitted or empty means no cover.",
      ),
      screenshot_refs: screenshotRefsProperty(
        "Screenshot references rendered like an app store gallery; at most eight.",
        [],
      ),
    },
  },
  UpdateOwnMcpServerCommand: {
    type: "object",
    additionalProperties: true,
    properties: {
      name: { type: "string" },
      description: { type: "string" },
      transport: { type: "string" },
      category_id: int64String(),
      category_code: { type: "string" },
      tags: { type: "array", items: { type: "string" } },
      icon_ref: { type: "string", pattern: "^drive://spaces/[^/]+/nodes/[^/]+$" },
      cover_ref: coverRefProperty(
        "Omitted leaves the stored cover unchanged; an empty string clears it.",
      ),
      screenshot_refs: screenshotRefsProperty(
        "Full replacement gallery: omitted leaves the screenshots unchanged; an empty array clears them.",
      ),
    },
  },
  UpsertOwnMcpConnectorCommand: {
    type: "object",
    additionalProperties: true,
    required: ["connector_key", "transport"],
    properties: {
      connector_key: { type: "string" },
      transport: { type: "string" },
      endpoint_url: { type: "string" },
      command_ref: { type: "string" },
      args_json: { type: "string" },
      env_schema_json: { type: "string" },
      auth_type: { type: "string" },
      secret_ref: { type: "string" },
      timeout_ms: { type: "integer" },
      retry_policy_json: { type: "string" },
    },
  },
  UpsertMcpToolCommand: {
    type: "object",
    additionalProperties: true,
    required: ["connector_id", "tool_key", "name"],
    properties: {
      connector_id: int64String(),
      tool_key: { type: "string" },
      name: { type: "string" },
      description: { type: "string" },
      input_schema_json: { type: "string" },
      output_schema_json: { type: "string" },
      risk_level: { type: "string" },
      requires_approval: { type: "boolean" },
      enabled: { type: "boolean" },
      sort_weight: { type: "integer" },
    },
  },
  UpsertMcpResourceCommand: {
    type: "object",
    additionalProperties: true,
    required: ["connector_id", "resource_key", "uri", "name"],
    properties: {
      connector_id: int64String(),
      resource_key: { type: "string" },
      uri: { type: "string" },
      name: { type: "string" },
      description: { type: "string" },
      mime_type: { type: "string" },
      enabled: { type: "boolean" },
    },
  },
  UpsertMcpPromptCommand: {
    type: "object",
    additionalProperties: true,
    required: ["connector_id", "prompt_key", "name"],
    properties: {
      connector_id: int64String(),
      prompt_key: { type: "string" },
      name: { type: "string" },
      description: { type: "string" },
      arguments_schema_json: { type: "string" },
      enabled: { type: "boolean" },
    },
  },
  FeaturedShelfItemRecord: {
    type: "object",
    additionalProperties: true,
    required: ["itemKey", "sortOrder", "installWithCollection"],
    properties: featuredShelfItemProperties,
  },
  FeaturedShelfRecord: {
    type: "object",
    additionalProperties: true,
    required: ["shelfCode", "scope", "kind", "title", "sortOrder", "items"],
    properties: featuredShelfProperties,
  },
  FeaturedShelfAdminRecord: {
    type: "object",
    additionalProperties: true,
    required: [
      "shelfCode",
      "scope",
      "kind",
      "title",
      "visibility",
      "allowedRoleCodes",
      "items",
    ],
    properties: {
      ...featuredShelfProperties,
      visibility: {
        type: "string",
        enum: ["private", "organization", "tenant", "public"],
      },
      allowedRoleCodes: {
        type: "array",
        items: { type: "string" },
        description: "IAM role codes allowed to see this shelf. An empty list means every role.",
      },
    },
  },
  FeaturedShelfMemberCommand: {
    type: "object",
    additionalProperties: true,
    required: ["itemKey"],
    properties: {
      itemKey: { type: "string", description: "MCP `serverKey` of the curated member." },
      sortOrder: { type: "integer", default: 0 },
      installWithCollection: { type: "boolean", default: true },
      displayName: { type: "string", nullable: true },
      displayDescription: { type: "string", nullable: true },
    },
  },
  UpsertFeaturedShelfCommand: {
    type: "object",
    additionalProperties: true,
    required: ["kind", "title", "members"],
    properties: {
      scope: { type: "string", enum: ["mcp"] },
      shelfCode: { type: "string" },
      kind: { type: "string", enum: ["item", "collection"] },
      title: { type: "string" },
      description: { type: "string", nullable: true },
      titleLocales: { type: "object", additionalProperties: { type: "string" } },
      descriptionLocales: { type: "object", additionalProperties: { type: "string" } },
      artworkUrl: { type: "string", nullable: true },
      sortOrder: { type: "integer", default: 0 },
      visibility: {
        type: "string",
        enum: ["private", "organization", "tenant", "public"],
        default: "public",
      },
      allowedRoleCodes: {
        type: "array",
        items: { type: "string" },
        default: [],
      },
      members: {
        type: "array",
        items: { $ref: "#/components/schemas/FeaturedShelfMemberCommand" },
        description: "The whole member set; omitted members are removed from the shelf.",
      },
    },
  },
};

/**
 * Backend-only header counters. The schema stays out of the app authority so
 * the marketplace document (and its SDK) never advertises an admin-only shape.
 */
const serverSummarySchema = {
  type: "object",
  additionalProperties: false,
  required: ["total", "active", "disabled"],
  properties: {
    total: {
      ...int64String(),
      description:
        "All non-deleted servers matching the summary filters in the caller's tenant and organization scope, across every page.",
    },
    active: {
      ...int64String(),
      description: "Matching servers whose lifecycle_status is active.",
    },
    disabled: {
      ...int64String(),
      description: "Matching servers whose lifecycle_status is disabled.",
    },
  },
};

const schemas = {
  ...structuredClone(sdkWorkEnvelopeComponentSchemas),
  ...domainSchemas,
  VisibilityPolicyRecord: {
    type: "object",
    additionalProperties: false,
    required: ["role_restriction_enabled", "version", "updated_at", "updated_by"],
    properties: {
      role_restriction_enabled: { type: "boolean" },
      version: int64String(),
      updated_at: { type: "string" },
      updated_by: int64String(),
    },
  },
  UpdateVisibilityPolicyCommand: {
    type: "object",
    additionalProperties: false,
    required: ["role_restriction_enabled", "expected_version"],
    properties: {
      role_restriction_enabled: { type: "boolean" },
      expected_version: int64String(),
    },
  },
};

function int64String() {
  return {
    type: "string",
    format: "int64",
    pattern: "^[0-9]+$",
    "x-sdkwork-int64-string": true,
  };
}

function typedSdkWorkListResponse(itemsRef) {
  return {
    allOf: [
      { $ref: "#/components/schemas/SdkWorkApiResponse" },
      {
        type: "object",
        required: ["data"],
        properties: {
          data: {
            type: "object",
            additionalProperties: false,
            required: ["items", "pageInfo"],
            properties: {
              items: { type: "array", items: { $ref: itemsRef } },
              pageInfo: { $ref: "#/components/schemas/PageInfo" },
            },
          },
        },
      },
    ],
  };
}

function listResponse(itemsRef) {
  return typedSdkWorkListResponse(itemsRef);
}

function resourceResponse(itemRef) {
  return typedSdkWorkResourceResponse(itemRef);
}

function commandResponse() {
  return {
    allOf: [
      { $ref: "#/components/schemas/SdkWorkApiResponse" },
      {
        type: "object",
        required: ["data"],
        properties: {
          data: { $ref: "#/components/schemas/SdkWorkCommandData" },
        },
      },
    ],
  };
}

/** Tenant-wide bulk status flip: the synchronous typed flip outcome. */
function bulkStatusResponse() {
  return {
    allOf: [
      { $ref: "#/components/schemas/SdkWorkApiResponse" },
      {
        type: "object",
        required: ["data"],
        properties: {
          data: { $ref: "#/components/schemas/McpBulkSetStatusResult" },
        },
      },
    ],
  };
}

/** Tenant-wide server summary: the three header counters inside `data`. */
function serverSummaryResponse() {
  return {
    allOf: [
      { $ref: "#/components/schemas/SdkWorkApiResponse" },
      {
        type: "object",
        required: ["data"],
        properties: {
          data: { $ref: "#/components/schemas/McpServerSummary" },
        },
      },
    ],
  };
}

/**
 * Backend-admin lifecycle narrowing for the server/category listings.
 *
 * The app catalog surfaces never declare it: their rows are always `active`,
 * so a closed server cannot re-enter the market through the parameter.
 * `deleted` is not listable (soft-deleted rows never appear) and the server
 * rejects it instead of widening the listing.
 */
function lifecycleStatusParameter() {
  return {
    name: "lifecycle_status",
    in: "query",
    required: false,
    description:
      "Backend-admin narrowing by lifecycle status. Omitted keeps every non-deleted row.",
    schema: { type: "string", enum: WRITABLE_LIFECYCLE_STATUSES },
  };
}

function listQueryParameters() {
  return [
    {
      name: "page",
      in: "query",
      required: false,
      description: "One-based page index for offset pagination. Default 1.",
      schema: { type: "integer", format: "int32", minimum: 1, default: 1 },
    },
    {
      name: "page_size",
      in: "query",
      required: false,
      description: "Page size for offset pagination. Default 20, maximum 200.",
      schema: { type: "integer", format: "int32", minimum: 1, maximum: 200, default: 20 },
    },
    {
      name: "cursor",
      in: "query",
      required: false,
      description: "Opaque cursor token from a previous list response pageInfo.nextCursor.",
      schema: { type: "string", minLength: 1, maxLength: 512 },
    },
    {
      name: "q",
      in: "query",
      required: false,
      description: "Generic free-text search keyword.",
      schema: { type: "string", maxLength: 256 },
    },
  ];
}

function catalogListParameters() {
  return [
    ...listQueryParameters(),
    {
      name: "category_code",
      in: "query",
      required: false,
      description:
        "One MCP server category code from the category registry. Omit it, or send `all`, to keep every category.",
      schema: { type: "string", maxLength: 128 },
    },
    {
      name: "role_codes",
      in: "query",
      required: false,
      description:
        "Comma-separated IAM role codes of the signed-in caller, used as the catalog's role scope. An empty value keeps the all-data view; a value keeps servers naming one of these roles plus the servers open to every role.",
      schema: { type: "string", maxLength: 1024 },
    },
  ];
}

/**
 * Backend-admin server summary filters: the list's catalog filters and
 * lifecycle narrowing, without its page window.
 */
function serverSummaryParameters() {
  return [
    ...catalogListParameters().filter(
      (parameter) => !["page", "page_size", "cursor"].includes(parameter.name),
    ),
    lifecycleStatusParameter(),
  ];
}

function invocationListParameters() {
  return [
    ...listQueryParameters(),
    {
      name: "server_id",
      in: "query",
      required: false,
      schema: int64String(),
    },
  ];
}

/**
 * Backend-admin collection listing: the standard list parameters plus the
 * admin-only `include_disabled` switch.
 *
 * The app-facing `mcp.listTools` / `mcp.listResources` / `mcp.listPrompts`
 * operations keep `listQueryParameters()`, so the marketplace contract never
 * grows the switch and stays enabled-only; the admin surface can ask for the
 * disabled rows `get*` already reads per key.
 */
function adminCollectionListParameters(collection) {
  return [
    ...listQueryParameters(),
    {
      name: "include_disabled",
      in: "query",
      required: false,
      description: `Admin-only switch: \`true\` also returns the disabled ${collection} of the server. Omitted or \`false\` keeps the enabled-only listing the app surface serves; pagination, ordering, and \`q\` are unchanged.`,
      schema: { type: "boolean", default: false },
    },
  ];
}

function adminToolListParameters() {
  return adminCollectionListParameters("tools");
}

function adminResourceListParameters() {
  return adminCollectionListParameters("resources");
}

function adminPromptListParameters() {
  return adminCollectionListParameters("prompts");
}

function catalogEntryListParameters() {
  return [
    ...listQueryParameters(),
    {
      name: "category_code",
      in: "query",
      required: false,
      description:
        "One MCP server category code from the category registry. Omit it, or send `all`, to keep every category.",
      schema: { type: "string", maxLength: 128 },
    },
  ];
}

/** The curated catalog scope of a featured-shelves read. */
function featuredShelfListParameters() {
  return [
    ...listQueryParameters(),
    {
      name: "scope",
      in: "query",
      required: false,
      description:
        "Catalog scope whose curated shelves are returned. The MCP service serves `mcp`; omitted defaults to it.",
      schema: { type: "string", enum: ["mcp"], default: "mcp" },
    },
  ];
}

/** The curated catalog scope named by a featured-shelf write path. */
function featuredScopeParam() {
  return {
    name: "scope",
    in: "path",
    required: true,
    description: "Catalog scope the shelf belongs to. The MCP service serves `mcp`.",
    schema: { type: "string", enum: ["mcp"] },
  };
}

const appRoutes = [
  route("get", "/app/v3/api/mcp/categories", "categories.list", listResponse("#/components/schemas/McpServerCategoryRecord"), listQueryParameters(), null, "mcp.marketplace.read"),
  route("get", "/app/v3/api/mcp/catalog/entries", "catalog.entries.list", listResponse("#/components/schemas/McpCatalogEntryRecord"), catalogEntryListParameters(), null, "mcp.marketplace.read"),
  route("get", "/app/v3/api/mcp/catalog/entries/{entryKey}", "catalog.entries.retrieve", resourceResponse("#/components/schemas/McpCatalogEntryRecord"), [pathParam("entryKey")], null, "mcp.marketplace.read"),
  route("get", "/app/v3/api/mcp/servers", "servers.list", listResponse("#/components/schemas/McpServerRecord"), catalogListParameters(), null, "mcp.marketplace.read"),
  route("post", "/app/v3/api/mcp/servers", "servers.create", resourceResponse("#/components/schemas/McpServerRecord"), [], "CreateOwnMcpServerCommand", "mcp.servers.create"),
  route("get", "/app/v3/api/mcp/servers/owned", "servers.owned.list", listResponse("#/components/schemas/McpServerRecord"), listQueryParameters(), null, "mcp.marketplace.read"),
  route("get", "/app/v3/api/mcp/servers/{serverKey}", "servers.retrieve", resourceResponse("#/components/schemas/McpServerRecord"), [pathParam("serverKey")], null, "mcp.marketplace.read"),
  route("patch", "/app/v3/api/mcp/servers/{serverKey}", "servers.update", resourceResponse("#/components/schemas/McpServerRecord"), [pathParam("serverKey")], "UpdateOwnMcpServerCommand", "mcp.servers.update"),
  noContentRoute("delete", "/app/v3/api/mcp/servers/{serverKey}", "servers.delete", [pathParam("serverKey")], "mcp.servers.delete"),
  route("get", "/app/v3/api/mcp/servers/{serverId}/tools", "servers.tools.list", listResponse("#/components/schemas/McpToolRecord"), [pathParamInt("serverId"), ...listQueryParameters()], null, "mcp.marketplace.read"),
  route("get", "/app/v3/api/mcp/servers/{serverId}/tools/{toolKey}", "servers.tools.retrieve", resourceResponse("#/components/schemas/McpToolRecord"), [pathParamInt("serverId"), pathParam("toolKey")], null, "mcp.marketplace.read"),
  route("get", "/app/v3/api/mcp/servers/{serverId}/resources", "servers.resources.list", listResponse("#/components/schemas/McpResourceRecord"), [pathParamInt("serverId"), ...listQueryParameters()], null, "mcp.marketplace.read"),
  route("get", "/app/v3/api/mcp/servers/{serverId}/resources/{resourceKey}", "servers.resources.retrieve", resourceResponse("#/components/schemas/McpResourceRecord"), [pathParamInt("serverId"), pathParam("resourceKey")], null, "mcp.marketplace.read"),
  route("get", "/app/v3/api/mcp/servers/{serverId}/prompts", "servers.prompts.list", listResponse("#/components/schemas/McpPromptRecord"), [pathParamInt("serverId"), ...listQueryParameters()], null, "mcp.marketplace.read"),
  route("get", "/app/v3/api/mcp/servers/{serverId}/prompts/{promptKey}", "servers.prompts.retrieve", resourceResponse("#/components/schemas/McpPromptRecord"), [pathParamInt("serverId"), pathParam("promptKey")], null, "mcp.marketplace.read"),
  route("post", "/app/v3/api/mcp/servers/{serverId}/connectors", "servers.connectors.create", resourceResponse("#/components/schemas/McpConnectorRecord"), [pathParamInt("serverId")], "UpsertOwnMcpConnectorCommand", "mcp.connectors.create"),
  noContentRoute("delete", "/app/v3/api/mcp/servers/{serverId}/connectors/{connectorKey}", "servers.connectors.delete", [pathParamInt("serverId"), pathParam("connectorKey")], "mcp.connectors.delete"),
  route("get", "/app/v3/api/mcp/invocations", "invocations.list", listResponse("#/components/schemas/McpInvocationRecord"), invocationListParameters(), null, "mcp.invocations.read"),
  route("get", "/app/v3/api/mcp/featured_shelves", "featuredShelves.list", listResponse("#/components/schemas/FeaturedShelfRecord"), featuredShelfListParameters(), null, "mcp.marketplace.read"),
];

const backendRoutes = [
  route("get", "/backend/v3/api/mcp/categories", "categories.list", listResponse("#/components/schemas/McpServerCategoryRecord"), [...listQueryParameters(), lifecycleStatusParameter()], null, "mcp.admin.marketplace.read"),
  route("get", "/backend/v3/api/mcp/categories/public", "categories.public.list", listResponse("#/components/schemas/McpServerCategoryRecord"), [...listQueryParameters(), lifecycleStatusParameter()], null, "mcp.admin.marketplace.read"),
  route("post", "/backend/v3/api/mcp/categories/public/{categoryCode}/import", "categories.public.import", resourceResponse("#/components/schemas/McpServerCategoryRecord"), [pathParam("categoryCode")], null, "mcp.admin.category.manage"),
  route("get", "/backend/v3/api/mcp/categories/templates", "categories.templates.retrieve", resourceResponse("#/components/schemas/CategoryTemplateCatalog"), [], null, "mcp.admin.category.manage"),
  route("post", "/backend/v3/api/mcp/categories/templates/{templateCode}/apply", "categories.templates.apply", resourceResponse("#/components/schemas/CategoryTemplateApplyResult"), [pathParam("templateCode")], "ApplyCategoryTemplateCommand", "mcp.admin.category.manage"),
  route("get", "/backend/v3/api/mcp/server_templates", "servers.templates.retrieve", resourceResponse("#/components/schemas/DataTemplateCatalog"), [], null, "mcp.admin.marketplace.read"),
  route("post", "/backend/v3/api/mcp/server_templates/{templateCode}/apply", "servers.templates.apply", resourceResponse("#/components/schemas/DataTemplateApplyResult"), [pathParam("templateCode")], "ApplyDataTemplateCommand", "mcp.admin.server.manage"),
  route("post", "/backend/v3/api/mcp/categories", "categories.create", resourceResponse("#/components/schemas/McpServerCategoryRecord"), [], "UpsertMcpServerCategoryCommand", "mcp.admin.category.manage"),
  route("get", "/backend/v3/api/mcp/categories/{categoryCode}", "categories.retrieve", resourceResponse("#/components/schemas/McpServerCategoryRecord"), [pathParam("categoryCode")], null, "mcp.admin.marketplace.read"),
  route("patch", "/backend/v3/api/mcp/categories/{categoryCode}", "categories.update", resourceResponse("#/components/schemas/McpServerCategoryRecord"), [pathParam("categoryCode")], "UpdateMcpServerCategoryCommand", "mcp.admin.category.manage"),
  route("post", "/backend/v3/api/mcp/categories/{categoryCode}/move", "categories.move", commandResponse(), [pathParam("categoryCode")], "MoveMcpServerCategoryCommand", "mcp.admin.category.manage"),
  route("post", "/backend/v3/api/mcp/categories/bulk_status", "categories.bulkStatus", bulkStatusResponse(), [], "SetMcpCategoriesStatusCommand", "mcp.admin.category.manage"),
  noContentRoute("delete", "/backend/v3/api/mcp/categories/{categoryCode}", "categories.delete", [pathParam("categoryCode")], "mcp.admin.category.manage"),
  route("get", "/backend/v3/api/mcp/servers", "servers.list", listResponse("#/components/schemas/McpServerRecord"), [...catalogListParameters(), lifecycleStatusParameter()], null, "mcp.admin.marketplace.read"),
  route("get", "/backend/v3/api/mcp/servers/public", "servers.public.list", listResponse("#/components/schemas/McpServerRecord"), catalogListParameters(), null, "mcp.admin.marketplace.read"),
  route("post", "/backend/v3/api/mcp/servers/public/{serverKey}/import", "servers.public.import", resourceResponse("#/components/schemas/McpServerRecord"), [pathParam("serverKey")], null, "mcp.admin.server.manage"),
  route("get", "/backend/v3/api/mcp/servers/public/publications", "servers.public.publications.list", listResponse("#/components/schemas/PublicMarketPublicationRecord"), listQueryParameters(), null, "mcp.admin.marketplace.read"),
  route("post", "/backend/v3/api/mcp/servers/public/{serverKey}/publish", "servers.public.publish", resourceResponse("#/components/schemas/PublicMarketPublicationRecord"), [pathParam("serverKey")], null, "mcp.admin.server.manage"),
  route("post", "/backend/v3/api/mcp/servers/public/{serverKey}/unpublish", "servers.public.unpublish", commandResponse(), [pathParam("serverKey")], null, "mcp.admin.server.manage"),
  route("get", "/backend/v3/api/mcp/servers/summary", "servers.summary.retrieve", serverSummaryResponse(), serverSummaryParameters(), null, "mcp.admin.marketplace.read"),
  route("post", "/backend/v3/api/mcp/servers", "servers.create", resourceResponse("#/components/schemas/McpServerRecord"), [], "CreateMcpServerCommand", "mcp.admin.server.manage"),
  route("put", "/backend/v3/api/mcp/servers/{serverKey}", "servers.update", resourceResponse("#/components/schemas/McpServerRecord"), [pathParam("serverKey")], "UpdateMcpServerCommand", "mcp.admin.server.manage"),
  noContentRoute("delete", "/backend/v3/api/mcp/servers/{serverKey}", "servers.delete", [pathParam("serverKey")], "mcp.admin.server.manage"),
  route("post", "/backend/v3/api/mcp/servers/bulk_status", "servers.bulkStatus", bulkStatusResponse(), [], "SetMcpServersStatusCommand", "mcp.admin.server.manage"),
  route("get", "/backend/v3/api/mcp/servers/{serverId}/connectors", "servers.connectors.list", listResponse("#/components/schemas/McpConnectorRecord"), [pathParamInt("serverId"), ...listQueryParameters()], null, "mcp.admin.marketplace.read"),
  route("post", "/backend/v3/api/mcp/servers/{serverId}/connectors", "servers.connectors.create", resourceResponse("#/components/schemas/McpConnectorRecord"), [pathParamInt("serverId")], "UpsertMcpConnectorCommand", "mcp.admin.server.manage"),
  route("get", "/backend/v3/api/mcp/servers/{serverId}/connectors/{connectorKey}", "servers.connectors.retrieve", resourceResponse("#/components/schemas/McpConnectorRecord"), [pathParamInt("serverId"), pathParam("connectorKey")], null, "mcp.admin.marketplace.read"),
  noContentRoute("delete", "/backend/v3/api/mcp/servers/{serverId}/connectors/{connectorKey}", "servers.connectors.delete", [pathParamInt("serverId"), pathParam("connectorKey")], "mcp.admin.server.manage"),
  route("get", "/backend/v3/api/mcp/servers/{serverId}/tools", "servers.tools.list", listResponse("#/components/schemas/McpToolRecord"), [pathParamInt("serverId"), ...adminToolListParameters()], null, "mcp.admin.marketplace.read"),
  route("post", "/backend/v3/api/mcp/servers/{serverId}/tools", "servers.tools.create", resourceResponse("#/components/schemas/McpToolRecord"), [pathParamInt("serverId")], "UpsertMcpToolCommand", "mcp.admin.server.manage"),
  route("get", "/backend/v3/api/mcp/servers/{serverId}/tools/{toolKey}", "servers.tools.retrieve", resourceResponse("#/components/schemas/McpToolRecord"), [pathParamInt("serverId"), pathParam("toolKey")], null, "mcp.admin.marketplace.read"),
  noContentRoute("delete", "/backend/v3/api/mcp/servers/{serverId}/tools/{toolKey}", "servers.tools.delete", [pathParamInt("serverId"), pathParam("toolKey")], "mcp.admin.server.manage"),
  route("get", "/backend/v3/api/mcp/servers/{serverId}/resources", "servers.resources.list", listResponse("#/components/schemas/McpResourceRecord"), [pathParamInt("serverId"), ...adminResourceListParameters()], null, "mcp.admin.marketplace.read"),
  route("post", "/backend/v3/api/mcp/servers/{serverId}/resources", "servers.resources.create", resourceResponse("#/components/schemas/McpResourceRecord"), [pathParamInt("serverId")], "UpsertMcpResourceCommand", "mcp.admin.server.manage"),
  route("get", "/backend/v3/api/mcp/servers/{serverId}/resources/{resourceKey}", "servers.resources.retrieve", resourceResponse("#/components/schemas/McpResourceRecord"), [pathParamInt("serverId"), pathParam("resourceKey")], null, "mcp.admin.marketplace.read"),
  noContentRoute("delete", "/backend/v3/api/mcp/servers/{serverId}/resources/{resourceKey}", "servers.resources.delete", [pathParamInt("serverId"), pathParam("resourceKey")], "mcp.admin.server.manage"),
  route("get", "/backend/v3/api/mcp/servers/{serverId}/prompts", "servers.prompts.list", listResponse("#/components/schemas/McpPromptRecord"), [pathParamInt("serverId"), ...adminPromptListParameters()], null, "mcp.admin.marketplace.read"),
  route("post", "/backend/v3/api/mcp/servers/{serverId}/prompts", "servers.prompts.create", resourceResponse("#/components/schemas/McpPromptRecord"), [pathParamInt("serverId")], "UpsertMcpPromptCommand", "mcp.admin.server.manage"),
  route("get", "/backend/v3/api/mcp/servers/{serverId}/prompts/{promptKey}", "servers.prompts.retrieve", resourceResponse("#/components/schemas/McpPromptRecord"), [pathParamInt("serverId"), pathParam("promptKey")], null, "mcp.admin.marketplace.read"),
  noContentRoute("delete", "/backend/v3/api/mcp/servers/{serverId}/prompts/{promptKey}", "servers.prompts.delete", [pathParamInt("serverId"), pathParam("promptKey")], "mcp.admin.server.manage"),
  route("get", "/backend/v3/api/mcp/invocations", "invocations.list", listResponse("#/components/schemas/McpInvocationRecord"), invocationListParameters(), null, "mcp.admin.invocation.read"),
  route("post", "/backend/v3/api/mcp/invocations", "invocations.create", resourceResponse("#/components/schemas/McpInvocationRecord"), [], "AppendMcpInvocationCommand", "mcp.admin.invocation.read"),
  route("get", "/backend/v3/api/mcp/visibility_policy", "visibilityPolicy.retrieve", resourceResponse("#/components/schemas/VisibilityPolicyRecord"), [], null, "mcp.admin.server.manage"),
  route("put", "/backend/v3/api/mcp/visibility_policy", "visibilityPolicy.update", resourceResponse("#/components/schemas/VisibilityPolicyRecord"), [], "UpdateVisibilityPolicyCommand", "mcp.admin.server.manage"),
  route("get", "/backend/v3/api/mcp/featured_shelves", "featuredShelves.list", listResponse("#/components/schemas/FeaturedShelfAdminRecord"), featuredShelfListParameters(), null, "mcp.admin.marketplace.read"),
  route("get", "/backend/v3/api/mcp/featured_shelves/public", "featuredShelves.public.list", listResponse("#/components/schemas/FeaturedShelfAdminRecord"), featuredShelfListParameters(), null, "mcp.admin.marketplace.read"),
  route("post", "/backend/v3/api/mcp/featured_shelves/public/{shelfCode}/import", "featuredShelves.public.import", resourceResponse("#/components/schemas/FeaturedShelfAdminRecord"), [pathParam("shelfCode")], null, "mcp.admin.category.manage"),
  route("put", "/backend/v3/api/mcp/featured_shelves/{scope}/{shelfCode}", "featuredShelves.update", resourceResponse("#/components/schemas/FeaturedShelfAdminRecord"), [featuredScopeParam(), pathParam("shelfCode")], "UpsertFeaturedShelfCommand", "mcp.admin.category.manage"),
  noContentRoute("delete", "/backend/v3/api/mcp/featured_shelves/{scope}/{shelfCode}", "featuredShelves.delete", [featuredScopeParam(), pathParam("shelfCode")], "mcp.admin.category.manage"),
];

function ref(name) {
  return { $ref: `#/components/schemas/${name}` };
}

function pathParam(name) {
  return { name, in: "path", required: true, schema: { type: "string" } };
}

function pathParamInt(name) {
  return {
    name,
    in: "path",
    required: true,
    schema: {
      type: "string",
      format: "int64",
      pattern: "^-?[0-9]+$",
      "x-sdkwork-int64-string": true,
    },
  };
}

function problemResponse() {
  return {
    description: "Problem detail",
    content: {
      "application/problem+json": {
        schema: ref("ProblemDetail"),
      },
    },
  };
}

function route(
  method,
  pathKey,
  operationId,
  responseSchema,
  parameters = [],
  bodySchemaName = null,
  permission = null,
) {
  const created = method === "post" && operationId.endsWith(".create");
  const successStatus = created ? "201" : "200";
  return {
    method,
    path: pathKey,
    operation: {
      tags: [TAG],
      summary: `MCP ${operationId}`,
      operationId,
      parameters,
      ...(bodySchemaName
        ? {
            requestBody: {
              required: true,
              content: {
                "application/json": {
                  schema: ref(bodySchemaName),
                },
              },
            },
          }
        : {}),
      responses: {
        [successStatus]: {
          description: created ? "Created" : "OK",
          content: {
            "application/json": {
              schema: responseSchema,
            },
          },
        },
        400: problemResponse(),
        401: problemResponse(),
        403: problemResponse(),
        404: problemResponse(),
      },
      security: [{ AuthToken: [], AccessToken: [] }],
      "x-sdkwork-owner": OWNER,
      "x-sdkwork-api-authority": "",
      "x-sdkwork-domain": DOMAIN,
      "x-sdkwork-resource": operationId.split(".")[0],
      "x-sdkwork-public": false,
      "x-sdkwork-api-surface": "",
      "x-sdkwork-request-context": "WebRequestContext",
      ...(permission ? { "x-sdkwork-permission": permission } : {}),
    },
  };
}

/**
 * A `DELETE` operation that removes a resource: `204` with no body
 * (`API_SPEC.md` §15.4), with the same problem responses as every other
 * operation of the surface.
 */
function noContentRoute(method, pathKey, operationId, parameters = [], permission = null) {
  const item = route(method, pathKey, operationId, null, parameters, null, permission);
  item.operation.responses = {
    204: { description: "Removed." },
    400: problemResponse(),
    401: problemResponse(),
    403: problemResponse(),
    404: problemResponse(),
  };
  return item;
}

function documentFor({ authority, routes, serverUrl, title, surface, extraSchemas = {} }) {
  const paths = {};
  for (const item of routes) {
    paths[item.path] ??= {};
    item.operation["x-sdkwork-api-authority"] = authority;
    item.operation["x-sdkwork-api-surface"] = surface;
    paths[item.path][item.method] = item.operation;
  }
  return {
    openapi: "3.1.2",
    info: {
      title,
      version: "0.1.0",
      "x-sdkwork-owner": OWNER,
      "x-sdkwork-api-authority": authority,
    },
    servers: [{ url: serverUrl }],
    tags: [{ name: TAG, description: "MCP API resources.", "x-sdk-nested-resource-surface": true }],
    paths,
    components: {
      securitySchemes: {
        AuthToken: { type: "http", scheme: "bearer", bearerFormat: "JWT" },
        AccessToken: { type: "apiKey", in: "header", name: "Access-Token" },
      },
      schemas: { ...schemas, ...extraSchemas },
    },
    "x-sdkwork-owner": OWNER,
    "x-sdkwork-api-authority": authority,
    "x-sdkwork-domain": DOMAIN,
    "x-sdkwork-standard-profile": "sdkwork-v3",
  };
}

const checkOnly = process.argv.includes("--check");
const outputs = [
  {
    file: path.join(workspaceRoot, "apis/app-api/mcp/mcp-app-api.openapi.json"),
    document: documentFor({
      authority: "sdkwork-mcp.app",
      routes: appRoutes,
      serverUrl: "http://127.0.0.1:18100",
      title: "SDKWork MCP App API",
      surface: "app-api",
    }),
  },
  {
    file: path.join(workspaceRoot, "apis/backend-api/mcp/mcp-backend-api.openapi.json"),
    document: documentFor({
      authority: "sdkwork-mcp.backend",
      routes: backendRoutes,
      serverUrl: "http://127.0.0.1:18101",
      title: "SDKWork MCP Backend API",
      surface: "backend-api",
      extraSchemas: {
        CategoryTemplateIndustryRecord: {
          type: "object",
          additionalProperties: false,
          required: ["industryCode", "name", "nameEn", "sortOrder"],
          properties: {
            industryCode: { type: "string", minLength: 1, maxLength: 128 },
            name: { type: "string", minLength: 1, maxLength: 255 },
            nameEn: { type: "string", minLength: 1, maxLength: 255 },
            sortOrder: { type: "integer", format: "int32" },
          },
        },
        CategoryTemplateNodeRecord: {
          type: "object",
          additionalProperties: false,
          required: ["code", "parentCode", "name", "nameEn", "description", "descriptionEn", "sortOrder", "iconRef", "tags"],
          properties: {
            code: { type: "string", minLength: 1, maxLength: 128 },
            parentCode: { type: ["string", "null"], minLength: 1, maxLength: 128 },
            name: { type: "string", minLength: 1, maxLength: 255 },
            nameEn: { type: "string", minLength: 1, maxLength: 255 },
            description: { type: ["string", "null"], maxLength: 2000 },
            descriptionEn: { type: ["string", "null"], maxLength: 2000 },
            sortOrder: { type: "integer", format: "int32" },
            iconRef: { type: ["string", "null"], maxLength: 512 },
            tags: { type: "array", items: { type: "string" }, default: [] },
          },
        },
        CategoryTemplateRecord: {
          type: "object",
          additionalProperties: false,
          required: [
            "templateCode", "industryCode", "industryName", "industryNameEn", "name", "nameEn",
            "description", "descriptionEn", "version", "sortOrder", "quickStart", "nodeCount",
            "maxDepth", "nodes",
          ],
          properties: {
            templateCode: { type: "string", minLength: 1, maxLength: 128 },
            industryCode: { type: "string", minLength: 1, maxLength: 128 },
            industryName: { type: "string", minLength: 1, maxLength: 255 },
            industryNameEn: { type: "string", minLength: 1, maxLength: 255 },
            name: { type: "string", minLength: 1, maxLength: 255 },
            nameEn: { type: "string", minLength: 1, maxLength: 255 },
            description: { type: "string", minLength: 1 },
            descriptionEn: { type: "string", minLength: 1 },
            version: { type: "string", minLength: 1, maxLength: 64 },
            sortOrder: { type: "integer", format: "int32" },
            quickStart: { type: "boolean" },
            nodeCount: { type: "integer", format: "int32", minimum: 0 },
            maxDepth: { type: "integer", format: "int32", minimum: 1, maximum: 5 },
            nodes: { type: "array", items: { $ref: "#/components/schemas/CategoryTemplateNodeRecord" } },
          },
        },
        CategoryTemplateCatalog: {
          type: "object",
          additionalProperties: false,
          required: ["catalogVersion", "updatedAt", "industries", "templates"],
          properties: {
            catalogVersion: { type: "string", minLength: 1, maxLength: 64 },
            updatedAt: { type: "string", format: "date-time" },
            industries: { type: "array", items: { $ref: "#/components/schemas/CategoryTemplateIndustryRecord" } },
            templates: { type: "array", items: { $ref: "#/components/schemas/CategoryTemplateRecord" } },
          },
        },
        ApplyCategoryTemplateCommand: {
          type: "object",
          additionalProperties: false,
          properties: {
            locale: {
              type: "string",
              enum: ["zh-CN", "en-US"],
              description: "Language of the created category names and descriptions; defaults to zh-CN.",
            },
          },
        },
        CategoryTemplateApplyResult: {
          type: "object",
          additionalProperties: false,
          required: [
            "templateCode", "templateVersion", "industryCode", "createdCount", "reusedCount",
            "totalCount", "items",
          ],
          properties: {
            templateCode: { type: "string", minLength: 1, maxLength: 128 },
            templateVersion: { type: "string", minLength: 1, maxLength: 64 },
            industryCode: { type: "string", minLength: 1, maxLength: 128 },
            createdCount: { type: "integer", format: "int32", minimum: 0 },
            reusedCount: { type: "integer", format: "int32", minimum: 0 },
            totalCount: { type: "integer", format: "int32", minimum: 0 },
            items: { type: "array", items: { $ref: "#/components/schemas/McpServerCategoryRecord" } },
          },
        },
        DataTemplateItemRecord: {
          type: "object",
          additionalProperties: false,
          required: ["itemCode", "categoryCode", "name", "nameEn", "description", "descriptionEn", "tags", "sortOrder"],
          properties: {
            itemCode: { type: "string", minLength: 1, maxLength: 128 },
            categoryCode: { type: "string", minLength: 1, maxLength: 128 },
            name: { type: "string", minLength: 1, maxLength: 255 },
            nameEn: { type: "string", minLength: 1, maxLength: 255 },
            description: { type: "string", minLength: 1, maxLength: 2000 },
            descriptionEn: { type: "string", minLength: 1, maxLength: 2000 },
            tags: { type: "array", items: { type: "string" }, default: [] },
            sortOrder: { type: "integer", format: "int32" },
          },
        },
        DataTemplateRecord: {
          type: "object",
          additionalProperties: false,
          required: [
            "templateCode", "industryCode", "industryName", "industryNameEn", "name", "nameEn",
            "description", "descriptionEn", "version", "sortOrder", "quickStart",
            "requiredCategoryCodes", "itemCount", "items",
          ],
          properties: {
            templateCode: { type: "string", minLength: 1, maxLength: 128 },
            industryCode: { type: "string", minLength: 1, maxLength: 128 },
            industryName: { type: "string", minLength: 1, maxLength: 255 },
            industryNameEn: { type: "string", minLength: 1, maxLength: 255 },
            name: { type: "string", minLength: 1, maxLength: 255 },
            nameEn: { type: "string", minLength: 1, maxLength: 255 },
            description: { type: "string", minLength: 1 },
            descriptionEn: { type: "string", minLength: 1 },
            version: { type: "string", minLength: 1, maxLength: 64 },
            sortOrder: { type: "integer", format: "int32" },
            quickStart: { type: "boolean" },
            requiredCategoryCodes: { type: "array", items: { type: "string" } },
            itemCount: { type: "integer", format: "int32", minimum: 0 },
            items: { type: "array", items: { $ref: "#/components/schemas/DataTemplateItemRecord" } },
          },
        },
        DataTemplateCatalog: {
          type: "object",
          additionalProperties: false,
          required: ["catalogVersion", "updatedAt", "industries", "templates"],
          properties: {
            catalogVersion: { type: "string", minLength: 1, maxLength: 64 },
            updatedAt: { type: "string", format: "date-time" },
            industries: { type: "array", items: { $ref: "#/components/schemas/CategoryTemplateIndustryRecord" } },
            templates: { type: "array", items: { $ref: "#/components/schemas/DataTemplateRecord" } },
          },
        },
        ApplyDataTemplateCommand: {
          type: "object",
          additionalProperties: false,
          properties: {
            locale: {
              type: "string",
              enum: ["zh-CN", "en-US"],
              description: "Language of the created server records; defaults to zh-CN.",
            },
          },
        },
        DataTemplateApplyResult: {
          type: "object",
          additionalProperties: false,
          required: ["templateCode", "templateVersion", "industryCode", "createdCount", "reusedCount", "totalCount"],
          properties: {
            templateCode: { type: "string", minLength: 1, maxLength: 128 },
            templateVersion: { type: "string", minLength: 1, maxLength: 64 },
            industryCode: { type: "string", minLength: 1, maxLength: 128 },
            createdCount: { type: "integer", format: "int32", minimum: 0 },
            reusedCount: { type: "integer", format: "int32", minimum: 0 },
            totalCount: { type: "integer", format: "int32", minimum: 0 },
          },
        },
        McpServerSummary: serverSummarySchema,
        PublicMarketPublicationRecord: {
          type: "object",
          additionalProperties: false,
          required: ["source_id", "source_key", "public_id"],
          properties: {
            source_id: int64String(),
            source_key: { type: "string" },
            public_id: int64String(),
          },
        },
      },
    }),
  },
];

if (!checkOnly) {
  for (const { file, document } of outputs) {
    mkdirSync(path.dirname(file), { recursive: true });
    writeFileSync(file, `${JSON.stringify(document, null, 2)}\n`, "utf8");
  }
} else {
  for (const { file } of outputs) {
    try {
      readFileSync(file, "utf8");
    } catch {
      console.error(`missing openapi: ${file}`);
      process.exit(1);
    }
  }
}

process.stdout.write(`[mcp_openapi_materialize] ok app=${appRoutes.length} backend=${backendRoutes.length}\n`);
