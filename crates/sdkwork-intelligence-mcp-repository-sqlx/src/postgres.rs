use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use sdkwork_featured_contract::{FeaturedShelfItemRecord, FeaturedShelfRecord};
use sdkwork_intelligence_mcp_service::{
    FeaturedShelfAdminRecord, McpCatalogSnapshot, McpResult, McpServiceError,
    UpsertFeaturedShelfCommand, FEATURED_MCP_SCOPE,
};
use sdkwork_mcp_contract::{
    normalize_allowed_role_codes, McpAuthKind, McpCatalogEntryRecord, McpCatalogPromptRecord,
    McpCatalogServerRecord, McpConnectorRecord, McpDataScope, McpHealthStatus, McpInvocationKind,
    McpInvocationRecord, McpLifecycleStatus, McpPromptRecord, McpPublishStatus, McpResourceRecord,
    McpServerCategoryRecord, McpServerRecord, McpServerSummary, McpToolRecord, McpTransportKind,
    McpVisibility, PublicMarketPublicationRecord, VisibilityPolicyRecord,
};
use sdkwork_utils_rust::data_visibility::VisibilityFilter;
use sdkwork_utils_rust::{normalize_category_filter, CatalogViewFilter, LIST_TOTAL_SQL_COLUMN};
use sdkwork_web_bootstrap::{CatalogCache, CatalogLoader, CatalogRefreshConfig, CatalogRefresher};
use sqlx::{PgPool, Postgres, Row, Transaction};

use crate::entity_ids::{new_mcp_snowflake_id, new_mcp_uuid};
use crate::json_util::{
    json_value_to_string, parse_json_value, string_list_from_json, string_list_to_json,
    string_map_from_json, string_map_to_json, timestamp_to_rfc3339,
};

const ACTIVE_ENTITY_FILTER: &str = "deleted_at IS NULL AND lifecycle_status <> 4";

/// Catalog visibility for application users. Only published (`active`) rows
/// that have not been soft-deleted are part of the catalog; drafts, disabled
/// and archived rows stay admin-only through [`ACTIVE_ENTITY_FILTER`].
const CATALOG_VISIBLE_FILTER: &str = "deleted_at IS NULL AND lifecycle_status = 1";

const CATEGORY_SELECT: &str = r#"
    id, uuid, tenant_id, organization_id, category_code, name, description, parent_id,
    sort_order, icon_ref, tags_json, attributes_json, lifecycle_status, version, created_at,
    updated_at, created_by, updated_by, deleted_at
"#;

const SERVER_SELECT: &str = r#"
    id, uuid, tenant_id, organization_id, owner_user_id, server_key, name, description,
    category_id, category_code, transport, visibility, data_scope, latest_connector_id,
    published_connector_id, health_status, last_checked_at, last_error_masked,
    lifecycle_status, tags_json,
    COALESCE((
        SELECT jsonb_agg(vg.role_code ORDER BY vg.role_code)
        FROM ai_mcp_visibility_grant vg
        WHERE vg.tenant_id = ai_mcp_server.tenant_id AND vg.resource_id = ai_mcp_server.id
    ), '[]') AS allowed_role_codes_json,
    icon_ref, cover_ref, screenshot_refs, published_at, deprecated_at,
    version, created_at, updated_at, created_by, updated_by, deleted_at
"#;

const CONNECTOR_SELECT: &str = r#"
    id, uuid, tenant_id, organization_id, server_id, connector_key, publish_status, transport,
    endpoint_url, command_ref, args_json, env_schema_json, auth_type, secret_ref, timeout_ms,
    retry_policy_json, config_hash, lifecycle_status, version, created_at, updated_at,
    created_by, updated_by, deleted_at
"#;

const TOOL_SELECT: &str = r#"
    id, uuid, tenant_id, organization_id, server_id, connector_id, tool_key, name, description,
    input_schema_json, output_schema_json, risk_level, requires_approval, enabled, lifecycle_status,
    rate_limit_policy_json, schema_hash, discovered_at, last_invoked_at, sort_weight, version,
    created_at, updated_at, created_by, updated_by, deleted_at
"#;

const RESOURCE_SELECT: &str = r#"
    id, uuid, tenant_id, organization_id, server_id, connector_id, resource_key, uri, name,
    description, mime_type, enabled, lifecycle_status, discovered_at, version, created_at,
    updated_at, created_by, updated_by, deleted_at
"#;

const PROMPT_SELECT: &str = r#"
    id, uuid, tenant_id, organization_id, server_id, connector_id, prompt_key, name, description,
    arguments_schema_json, enabled, lifecycle_status, discovered_at, version, created_at, updated_at,
    created_by, updated_by, deleted_at
"#;

const INVOCATION_SELECT: &str = r#"
    id, uuid, tenant_id, organization_id, user_id, server_id, connector_id, invocation_kind,
    target_key, request_id, trace_id, idempotency_key, request_json, response_json, status,
    error_message, duration_ms, invoked_at, created_at
"#;

/// Invocation page: one static statement whose nullable binds express every
/// filter combination, so the store owns optional `server_id`, owner `user_id`,
/// keyword filtering and the page window instead of four hand-written variants.
///
/// `$1` is the tenant, `$2` the optional `server_id`, `$3` the optional owner
/// `user_id`, `$4` the lowercased keyword pattern and `$5`/`$6` the page
/// window. A `NULL` bind disables its predicate: the backend admin list passes
/// `NULL` for `$2`/`$3` and reads every tenant row, while the application
/// surface binds the caller's user id so it can only read its own payloads.
///
/// `COUNT(*) OVER()` runs after the predicates, so the window total is the
/// filtered count while `LIMIT`/`OFFSET` return one page.
const INVOCATION_PAGE_SQL: &str = r#"
    SELECT
        id, uuid, tenant_id, organization_id, user_id, server_id, connector_id, invocation_kind,
        target_key, request_id, trace_id, idempotency_key, request_json, response_json, status,
        error_message, duration_ms, invoked_at, created_at,
        COUNT(*) OVER() AS __list_total
    FROM ai_mcp_invocation_log
    WHERE tenant_id = $1 AND organization_id = $7
      AND ($2::bigint IS NULL OR server_id = $2)
      AND ($3::bigint IS NULL OR user_id = $3)
      AND ($4::text IS NULL OR target_key ILIKE $4)
    ORDER BY invoked_at DESC, id DESC
    LIMIT $5 OFFSET $6
"#;

/// Admin server page: `COUNT(*) OVER()` runs after the filters, so the window
/// total is the filtered count while `LIMIT`/`OFFSET` return one page.
///
/// `$2` is the normalized category code, `$3` the caller's IAM role scope,
/// `$4` the lowercased keyword pattern, `$5` the optional lifecycle-status
/// narrowing, `$6`/`$7` the page window and `$8` the resolved organization
/// scope. Parameters stay consecutive:
/// PostgreSQL counts the highest `$n` in the text, so a numbering gap makes
/// the bind message short by the gap size and every call fails. The role
/// predicate is an admin
/// preview filter over the normalized grants: an empty scope keeps every row,
/// otherwise open rows plus rows granting a named role. Soft-deleted rows
/// (`lifecycle_status = 4`) never appear, whatever the narrowing.
const SERVER_PAGE_SQL: &str = r#"
    SELECT
        id, uuid, tenant_id, organization_id, owner_user_id, server_key, name, description,
        category_id, category_code, transport, visibility, data_scope, latest_connector_id,
        published_connector_id, health_status, last_checked_at, last_error_masked,
        lifecycle_status, tags_json,
        COALESCE((
            SELECT jsonb_agg(vg.role_code ORDER BY vg.role_code)
            FROM ai_mcp_visibility_grant vg
            WHERE vg.tenant_id = ai_mcp_server.tenant_id AND vg.resource_id = ai_mcp_server.id
        ), '[]') AS allowed_role_codes_json,
        icon_ref, cover_ref, screenshot_refs, published_at, deprecated_at,
        version, created_at, updated_at, created_by, updated_by, deleted_at,
        COUNT(*) OVER() AS __list_total
    FROM ai_mcp_server
    WHERE tenant_id = $1 AND deleted_at IS NULL AND lifecycle_status <> 4
      AND organization_id = $8
      AND ($2::text IS NULL OR LOWER(category_code) = $2)
      AND (cardinality($3::text[]) = 0
           OR role_restricted = FALSE
           OR EXISTS (
               SELECT 1 FROM ai_mcp_visibility_grant preview_grant
               WHERE preview_grant.tenant_id = ai_mcp_server.tenant_id
                 AND preview_grant.resource_id = ai_mcp_server.id
                 AND preview_grant.role_code = ANY($3::text[])
           ))
      AND ($4::text IS NULL
           OR LOWER(server_key) LIKE $4
           OR LOWER(name) LIKE $4
           OR LOWER(COALESCE(description, '')) LIKE $4
           OR LOWER(COALESCE(category_code, '')) LIKE $4
           OR LOWER(tags_json::text) LIKE $4)
      AND ($5::smallint IS NULL OR lifecycle_status = $5)
    ORDER BY created_at DESC, id DESC
    LIMIT $6 OFFSET $7
"#;

/// Public-market server page: active, non-private tenant-global
/// (`organization_id = 0`) rows of the verified tenant.
const PUBLIC_SERVER_PAGE_SQL: &str = r#"
    SELECT
        id, uuid, tenant_id, organization_id, owner_user_id, server_key, name, description,
        category_id, category_code, transport, visibility, data_scope, latest_connector_id,
        published_connector_id, health_status, last_checked_at, last_error_masked,
        lifecycle_status, tags_json,
        COALESCE((
            SELECT jsonb_agg(vg.role_code ORDER BY vg.role_code)
            FROM ai_mcp_visibility_grant vg
            WHERE vg.tenant_id = ai_mcp_server.tenant_id AND vg.resource_id = ai_mcp_server.id
        ), '[]') AS allowed_role_codes_json,
        icon_ref, cover_ref, screenshot_refs, published_at, deprecated_at,
        version, created_at, updated_at, created_by, updated_by, deleted_at,
        COUNT(*) OVER() AS __list_total
    FROM ai_mcp_server
    WHERE tenant_id = $1 AND organization_id = 0
      AND deleted_at IS NULL AND lifecycle_status = 1
      AND visibility <> 'private'
      AND ($2::text IS NULL OR LOWER(category_code) = $2)
      AND (cardinality($3::text[]) = 0
           OR role_restricted = FALSE
           OR EXISTS (
               SELECT 1 FROM ai_mcp_visibility_grant preview_grant
               WHERE preview_grant.tenant_id = ai_mcp_server.tenant_id
                 AND preview_grant.resource_id = ai_mcp_server.id
                 AND preview_grant.role_code = ANY($3::text[])
           ))
      AND ($4::text IS NULL
           OR LOWER(server_key) LIKE $4
           OR LOWER(name) LIKE $4
           OR LOWER(COALESCE(description, '')) LIKE $4
           OR LOWER(COALESCE(category_code, '')) LIKE $4
           OR LOWER(tags_json::text) LIKE $4)
    ORDER BY created_at DESC, id DESC
    LIMIT $5 OFFSET $6
"#;

/// Admin server summary: one aggregate statement over the same filtered set as
/// [`SERVER_PAGE_SQL`], without its page window.
///
/// `$1` is the tenant, `$2` the normalized category code, `$3` the caller's
/// IAM role scope, `$4` the lowercased keyword pattern, `$5` the optional
/// lifecycle-status narrowing and `$6` the resolved organization scope. The
/// organization predicate is the same exact-lane equality the list uses: no
/// widening and no analytics exception. Soft-deleted rows (`deleted_at` set or
/// `lifecycle_status = 4`) never count, whatever the narrowing.
///
/// `total` counts every matching row, not one page. `active` and `disabled`
/// count the lifecycle codes 1 and 2 inside that same filtered set.
const SERVER_SUMMARY_SQL: &str = r#"
    SELECT
        COUNT(*) AS total,
        COUNT(*) FILTER (WHERE lifecycle_status = 1) AS active,
        COUNT(*) FILTER (WHERE lifecycle_status = 2) AS disabled
    FROM ai_mcp_server
    WHERE tenant_id = $1 AND deleted_at IS NULL AND lifecycle_status <> 4
      AND organization_id = $6
      AND ($2::text IS NULL OR LOWER(category_code) = $2)
      AND (cardinality($3::text[]) = 0
           OR role_restricted = FALSE
           OR EXISTS (
               SELECT 1 FROM ai_mcp_visibility_grant preview_grant
               WHERE preview_grant.tenant_id = ai_mcp_server.tenant_id
                 AND preview_grant.resource_id = ai_mcp_server.id
                 AND preview_grant.role_code = ANY($3::text[])
           ))
      AND ($4::text IS NULL
           OR LOWER(server_key) LIKE $4
           OR LOWER(name) LIKE $4
           OR LOWER(COALESCE(description, '')) LIKE $4
           OR LOWER(COALESCE(category_code, '')) LIKE $4
           OR LOWER(tags_json::text) LIKE $4)
      AND ($5::smallint IS NULL OR lifecycle_status = $5)
"#;

/// Tenant-wide bulk server status flip: one statement moves every live row
/// at the source status (`$2`) to the target status (`$3`), optionally
/// narrowed to one normalized category code (`$4`). Rows already at the
/// target are untouched, so a repeated call is a no-op reporting zero.
///
/// The `(tenant_id, lifecycle_status, updated_at)` index serves the tenant +
/// source-status seek; the category narrowing stays a residual filter over
/// the moved set.
const SERVER_SET_STATUS_SQL: &str = r#"
    UPDATE ai_mcp_server
    SET lifecycle_status = $3, version = version + 1, updated_at = CURRENT_TIMESTAMP
    WHERE tenant_id = $1 AND organization_id = $5
      AND deleted_at IS NULL
      AND lifecycle_status = $2
      AND ($4::text IS NULL OR LOWER(category_code) = $4)
"#;

/// Tenant-wide bulk category status flip, scoped to the caller's own tenant
/// rows: platform rows at tenant `0` are shared registry rows and a tenant
/// administrator must never move them for every tenant.
const CATEGORY_SET_STATUS_SQL: &str = r#"
    UPDATE ai_mcp_server_category
    SET lifecycle_status = $3, version = version + 1, updated_at = CURRENT_TIMESTAMP
    WHERE tenant_id = $1 AND organization_id = $4
      AND deleted_at IS NULL
      AND lifecycle_status = $2
"#;

/// Catalog server page: same shape as [`SERVER_PAGE_SQL`] restricted to
/// catalog-visible rows, so drafts and disabled servers never enter the total.
///
/// `$1` is the tenant, `$2` the caller's organization id, `$3` the caller's
/// user id, `$4` the normalized category code, `$5` the tenant policy switch,
/// `$6` the caller's IAM role scope, `$7` the lowercased keyword pattern and
/// `$8`/`$9` the page window.
/// The visibility predicate gives `tenant` and `public` rows to the whole
/// tenant, `organization` rows to the caller's organization (`0` is the
/// tenant-level sentinel) and `private` rows to their owner.
const CATALOG_SERVER_PAGE_SQL: &str = r#"
    SELECT
        id, uuid, tenant_id, organization_id, owner_user_id, server_key, name, description,
        category_id, category_code, transport, visibility, data_scope, latest_connector_id,
        published_connector_id, health_status, last_checked_at, last_error_masked,
        lifecycle_status, tags_json,
        COALESCE((
            SELECT jsonb_agg(vg.role_code ORDER BY vg.role_code)
            FROM ai_mcp_visibility_grant vg
            WHERE vg.tenant_id = ai_mcp_server.tenant_id AND vg.resource_id = ai_mcp_server.id
        ), '[]') AS allowed_role_codes_json,
        icon_ref, cover_ref, screenshot_refs, published_at, deprecated_at,
        version, created_at, updated_at, created_by, updated_by, deleted_at,
        COUNT(*) OVER() AS __list_total
    FROM ai_mcp_server
    WHERE tenant_id = $1 AND deleted_at IS NULL AND lifecycle_status = 1
      AND (visibility IN ('tenant', 'public')
           OR (visibility = 'organization' AND organization_id = $2)
           OR (visibility = 'private' AND owner_user_id = $3))
      AND ($4::text IS NULL OR LOWER(category_code) = $4)
      AND ($5::boolean = FALSE
           OR role_restricted = FALSE
           OR EXISTS (
               SELECT 1 FROM ai_mcp_visibility_grant visibility_grant
               WHERE visibility_grant.tenant_id = ai_mcp_server.tenant_id
                 AND visibility_grant.resource_id = ai_mcp_server.id
                 AND visibility_grant.role_code = ANY($6::text[])
           ))
      AND ($7::text IS NULL
           OR LOWER(server_key) LIKE $7
           OR LOWER(name) LIKE $7
           OR LOWER(COALESCE(description, '')) LIKE $7
           OR LOWER(COALESCE(category_code, '')) LIKE $7
           OR LOWER(tags_json::text) LIKE $7)
    ORDER BY updated_at DESC, server_key ASC
    LIMIT $8 OFFSET $9
"#;

/// Admin category page: `$2` is the normalized category code, `$3` the
/// lowercased keyword pattern, `$4` the optional lifecycle-status narrowing
/// and `$5`/`$6` the page window. Soft-deleted rows never appear.
const CATEGORY_PAGE_SQL: &str = r#"
    SELECT
        id, uuid, tenant_id, organization_id, category_code, name, description, parent_id,
        sort_order, icon_ref, tags_json, attributes_json, lifecycle_status, version, created_at,
        updated_at, created_by, updated_by, deleted_at,
        COUNT(*) OVER() AS __list_total
    FROM ai_mcp_server_category
    WHERE tenant_id = $1 AND organization_id = $7
      AND deleted_at IS NULL AND lifecycle_status <> 4
      AND ($2::text IS NULL OR LOWER(category_code) = $2)
      AND ($3::text IS NULL
           OR LOWER(category_code) LIKE $3
           OR LOWER(name) LIKE $3
           OR LOWER(COALESCE(description, '')) LIKE $3)
      AND ($4::smallint IS NULL OR lifecycle_status = $4)
    ORDER BY sort_order ASC, created_at DESC, id DESC
    LIMIT $5 OFFSET $6
"#;

/// Catalog category page: same shape as [`CATEGORY_PAGE_SQL`] restricted to
/// the marketplace taxonomy.
const CATALOG_CATEGORY_PAGE_SQL: &str = r#"
    SELECT
        id, uuid, tenant_id, organization_id, category_code, name, description, parent_id,
        sort_order, icon_ref, tags_json, attributes_json, lifecycle_status, version, created_at,
        updated_at, created_by, updated_by, deleted_at,
        COUNT(*) OVER() AS __list_total
    FROM ai_mcp_server_category
    WHERE tenant_id = $1 AND organization_id = $6
      AND deleted_at IS NULL AND lifecycle_status = 1
      AND ($2::text IS NULL OR LOWER(category_code) = $2)
      AND ($3::text IS NULL
           OR LOWER(category_code) LIKE $3
           OR LOWER(name) LIKE $3
           OR LOWER(COALESCE(description, '')) LIKE $3)
    ORDER BY sort_order ASC, category_code ASC
    LIMIT $4 OFFSET $5
"#;

/// Admin connector page for one server.
///
/// `$1` is the tenant, `$2` the server id, `$3` the resolved organization,
/// `$4` the lowercased keyword pattern and `$5`/`$6` the page window.
/// `COUNT(*) OVER()` runs after the filters, so
/// the window total is the filtered count while `LIMIT`/`OFFSET` return one
/// page; the keyword matches `connector_key` like the in-memory filter it
/// replaces.
const CONNECTOR_PAGE_SQL: &str = r#"
    SELECT
        id, uuid, tenant_id, organization_id, server_id, connector_key, publish_status, transport,
        endpoint_url, command_ref, args_json, env_schema_json, auth_type, secret_ref, timeout_ms,
        retry_policy_json, config_hash, lifecycle_status, version, created_at, updated_at,
        created_by, updated_by, deleted_at,
        COUNT(*) OVER() AS __list_total
    FROM ai_mcp_connector
    WHERE tenant_id = $1 AND server_id = $2 AND organization_id = $3
      AND deleted_at IS NULL AND lifecycle_status <> 4
      AND ($4::text IS NULL OR LOWER(connector_key) LIKE $4)
    ORDER BY created_at DESC, id DESC
    LIMIT $5 OFFSET $6
"#;

/// Selected columns of one marketplace catalog entry, alias `entry`.
///
/// The category display name is resolved with a correlated lookup inside the
/// entry's own tenant + organization scope. This constant stays the by-key
/// read; the paged listing resolves the same label once for the whole page
/// through [`CATALOG_ENTRY_PAGE_SQL`].
const CATALOG_ENTRY_SELECT: &str = r#"
    entry.id, entry.uuid, entry.tenant_id, entry.organization_id, entry.entry_key,
    entry.name, entry.vendor, entry.category_code,
    (
        SELECT category.name
        FROM ai_mcp_server_category AS category
        WHERE category.category_code = entry.category_code
          AND category.tenant_id = entry.tenant_id
          AND category.organization_id = entry.organization_id
          AND category.deleted_at IS NULL
          AND category.lifecycle_status = 1
        LIMIT 1
    ) AS category_name,
    entry.icon_ref, entry.homepage, entry.summary, entry.description, entry.tags_json,
    entry.auth_json, entry.prompt_variables_json, entry.featured, entry.published,
    entry.sort_order, entry.lifecycle_status, entry.version, entry.created_at,
    entry.updated_at, entry.created_by, entry.updated_by
"#;

/// Server mounts of a catalog entry page.
///
/// One statement covers every entry id of the page (`$2` is the id array), so
/// nesting never runs a query per entry. `$1` is the tenant.
const CATALOG_ENTRY_SERVERS_SQL: &str = r#"
    SELECT
        server.entry_id, server.server_key, server.server_name, server.url, server.transport,
        server.command_ref, server.args_json, server.headers_json, server.env_json,
        server.oauth_resource, server.oauth_token_env, server.credential_bindings_json,
        server.header_credential_bindings_json, server.sort_order
    FROM ai_mcp_catalog_server AS server
    JOIN ai_mcp_catalog_entry AS entry
      ON entry.id = server.entry_id
     AND entry.tenant_id = server.tenant_id
     AND entry.organization_id = server.organization_id
    WHERE server.tenant_id = $1
      AND server.entry_id = ANY($2::bigint[])
      AND server.deleted_at IS NULL
      AND server.lifecycle_status = 1
    ORDER BY server.entry_id ASC, server.sort_order ASC, server.server_key ASC
"#;

/// Guided prompts of a catalog entry page, batched exactly like
/// [`CATALOG_ENTRY_SERVERS_SQL`].
const CATALOG_ENTRY_PROMPTS_SQL: &str = r#"
    SELECT prompt.entry_id, prompt.prompt_key, prompt.server_key, prompt.title, prompt."text",
           prompt.sort_order
    FROM ai_mcp_catalog_prompt AS prompt
    JOIN ai_mcp_catalog_entry AS entry
      ON entry.id = prompt.entry_id
     AND entry.tenant_id = prompt.tenant_id
     AND entry.organization_id = prompt.organization_id
    WHERE prompt.tenant_id = $1
      AND prompt.entry_id = ANY($2::bigint[])
      AND prompt.deleted_at IS NULL
      AND prompt.lifecycle_status = 1
    ORDER BY prompt.entry_id ASC, prompt.sort_order ASC, prompt.prompt_key ASC
"#;

/// Published catalog entry page for the application marketplace.
///
/// `$1` is the tenant, `$2` the caller's organization id, `$3` the normalized
/// category code, `$4` the lowercased keyword pattern and `$5`/`$6` the page
/// window. `COUNT(*) OVER()` runs after the predicates, so the window total is
/// the filtered count while `LIMIT`/`OFFSET` return one page.
///
/// The list serves what the market publishes: catalog-visible
/// (`lifecycle_status = 1`), not soft-deleted and `published`. The declared
/// base-data fallback keeps the caller's exact scope primary: a `TENANT` login
/// (`$2 = 0`) reads only tenant-global (`organization_id = 0`) entries, and an
/// `ORGANIZATION` login reads its own organization entries plus the
/// tenant-global entries no live published organization row with the same
/// `entry_key` shadows. Every row keeps `organization_id`, so the tiers stay
/// distinguishable and no other organization or tenant is ever included.
///
/// The category label is resolved once per page through a `ROW_NUMBER()` join
/// over the registry instead of a correlated lookup for every entry row; the
/// `LEFT JOIN` preserves entries whose category has no live registry row, which
/// the scalar subquery also resolved to `NULL`. The keyword predicate is one
/// folded `ILIKE` over the searchable text columns so the `pg_trgm` GIN
/// expression index from migration 0008 can serve it. A tsvector index is not an
/// option here: the catalog is seeded in zh-CN, and PostgreSQL's text search
/// parsers split on whitespace and punctuation, so Chinese substrings never
/// become the lexemes a `@@` query could match.
const CATALOG_ENTRY_PAGE_SQL: &str = r#"
    SELECT
        entry.id, entry.uuid, entry.tenant_id, entry.organization_id, entry.entry_key,
        entry.name, entry.vendor, entry.category_code,
        category.name AS category_name,
        entry.icon_ref, entry.homepage, entry.summary, entry.description, entry.tags_json,
        entry.auth_json, entry.prompt_variables_json, entry.featured, entry.published,
        entry.sort_order, entry.lifecycle_status, entry.version, entry.created_at,
        entry.updated_at, entry.created_by, entry.updated_by,
        COUNT(*) OVER() AS __list_total
    FROM ai_mcp_catalog_entry AS entry
    LEFT JOIN (
        SELECT c.category_code, c.organization_id, c.name,
               ROW_NUMBER() OVER (PARTITION BY c.organization_id, c.category_code ORDER BY c.id DESC) AS rn
        FROM ai_mcp_server_category c
        WHERE c.deleted_at IS NULL AND c.lifecycle_status = 1 AND c.tenant_id = $1
    ) category
      ON category.category_code = entry.category_code
     AND category.organization_id = entry.organization_id AND category.rn = 1
    WHERE entry.tenant_id = $1
      AND entry.deleted_at IS NULL
      AND entry.lifecycle_status = 1
      AND entry.published = TRUE
      AND (
          entry.organization_id = $2::bigint
          OR (
              entry.organization_id = 0
              AND $2::bigint <> 0
              AND NOT EXISTS (
                  SELECT 1 FROM ai_mcp_catalog_entry AS own_entry
                  WHERE own_entry.tenant_id = entry.tenant_id
                    AND own_entry.organization_id = $2::bigint
                    AND own_entry.entry_key = entry.entry_key
                    AND own_entry.deleted_at IS NULL
                    AND own_entry.lifecycle_status = 1
                    AND own_entry.published = TRUE
              )
          )
      )
      AND ($3::text IS NULL OR LOWER(entry.category_code) = $3)
      AND ($4::text IS NULL
           OR (coalesce(entry.entry_key, '') || ' ' || coalesce(entry.name, '') || ' '
               || coalesce(entry.vendor, '') || ' ' || coalesce(entry.summary, '') || ' '
               || coalesce(entry.description, '') || ' ' || coalesce(entry.tags_json::text, '')) ILIKE $4)
    ORDER BY entry.sort_order ASC, entry.entry_key ASC
    LIMIT $5 OFFSET $6
"#;

/// The whole published catalog entry set of one tenant, in catalog order.
///
/// Unpaged and unfiltered: the snapshot keeps every published entry of the
/// tenant and applies the caller's organization lane, the category and the
/// keyword in memory, so one refill serves every reader and every page. The
/// predicates, the category label join and the ordering are the ones
/// [`CATALOG_ENTRY_PAGE_SQL`] applies before `LIMIT`; only the organization
/// lane, the category and the keyword predicates are left to the reader, which
/// is why the statement binds just `$1` (the tenant).
const CATALOG_ENTRY_FILL_SQL: &str = r#"
    SELECT
        entry.id, entry.uuid, entry.tenant_id, entry.organization_id, entry.entry_key,
        entry.name, entry.vendor, entry.category_code,
        category.name AS category_name,
        entry.icon_ref, entry.homepage, entry.summary, entry.description, entry.tags_json,
        entry.auth_json, entry.prompt_variables_json, entry.featured, entry.published,
        entry.sort_order, entry.lifecycle_status, entry.version, entry.created_at,
        entry.updated_at, entry.created_by, entry.updated_by
    FROM ai_mcp_catalog_entry AS entry
    LEFT JOIN (
        SELECT c.category_code, c.organization_id, c.name,
               ROW_NUMBER() OVER (PARTITION BY c.organization_id, c.category_code ORDER BY c.id DESC) AS rn
        FROM ai_mcp_server_category c
        WHERE c.deleted_at IS NULL AND c.lifecycle_status = 1 AND c.tenant_id = $1
    ) category
      ON category.category_code = entry.category_code
     AND category.organization_id = entry.organization_id AND category.rn = 1
    WHERE entry.tenant_id = $1
      AND entry.deleted_at IS NULL
      AND entry.lifecycle_status = 1
      AND entry.published = TRUE
    ORDER BY entry.sort_order ASC, entry.entry_key ASC
"#;

/// One catalog entry by key, nested with its server mounts and prompts.
///
/// `$1` is the tenant, `$2` the caller's organization id and `$3` the entry
/// key. The by-key read shares the list's published gate (`lifecycle_status
/// = 1` and `published`): a draft, disabled or unpublished entry stays
/// hidden instead of leaking through a guessed key. The declared base-data
/// fallback resolves deterministically: the caller's organization row wins
/// and the tenant-global row is consulted only when no organization row
/// matches. A `TENANT` login reads only the tenant-global row.
fn catalog_entry_get_sql() -> String {
    format!(
        r#"
        SELECT {CATALOG_ENTRY_SELECT}
        FROM ai_mcp_catalog_entry AS entry
        WHERE entry.tenant_id = $1
          AND (
              entry.organization_id = $2::bigint
              OR (entry.organization_id = 0 AND $2::bigint <> 0)
          )
          AND entry.entry_key = $3
          AND entry.deleted_at IS NULL
          AND entry.lifecycle_status = 1
          AND entry.published = TRUE
        ORDER BY (entry.organization_id = $2::bigint) DESC, entry.updated_at DESC, entry.id DESC
        LIMIT 1
        "#
    )
}

/// Visibility scope predicate shared by every catalog read of `ai_mcp_server`.
///
/// `tenant` and `public` rows are visible to the whole tenant; `organization`
/// rows only to a caller inside that organization (`0` is the tenant-level
/// sentinel) and `private` rows only to their owner. The two placeholders are
/// passed in so each statement can position its own bind parameters while all
/// catalog statements keep the same rule: `$2` is the organization id and `$3`
/// the user id in [`CATALOG_SERVER_PAGE_SQL`], `list_catalog_servers` and the
/// `get_catalog_server`/`catalog_server_exists` statements.
fn catalog_visibility_scope(organization_param: &str, user_param: &str) -> String {
    format!(
        "(visibility IN ('tenant', 'public') \
         OR (visibility = 'organization' AND organization_id = {organization_param}) \
         OR (visibility = 'private' AND owner_user_id = {user_param}))"
    )
}

/// Catalog server lookup by key: the catalog lifecycle gate plus the caller's
/// visibility scope narrowed to one `server_key`.
///
/// `$1` is the tenant, `$2` the caller's organization id, `$3` the caller's
/// user id, `$4` the server key, `$5` the tenant policy switch and `$6` the
/// caller's role scope.
fn catalog_server_get_sql() -> String {
    format!(
        r#"
        SELECT {SERVER_SELECT}
        FROM ai_mcp_server
        WHERE tenant_id = $1 AND {CATALOG_VISIBLE_FILTER}
          AND {}
          AND server_key = $4
          AND ($5::boolean = FALSE
               OR role_restricted = FALSE
               OR EXISTS (
                   SELECT 1 FROM ai_mcp_visibility_grant visibility_grant
                   WHERE visibility_grant.tenant_id = ai_mcp_server.tenant_id
                     AND visibility_grant.resource_id = ai_mcp_server.id
                     AND visibility_grant.role_code = ANY($6::text[])
               ))
        LIMIT 1
        "#,
        catalog_visibility_scope("$2", "$3")
    )
}

/// Catalog server lookup by id: the same lifecycle gate and caller scope as
/// [`catalog_server_get_sql`], narrowed to one `id` so an app-facing
/// sub-resource read cannot reach a parent server the catalog hides and can
/// resolve the parent server's owning organization for its child query.
///
/// `$1` is the tenant, `$2` the caller's organization id, `$3` the caller's
/// user id, `$4` the server id, `$5` the tenant policy switch and `$6` the
/// caller's role scope.
fn catalog_server_get_by_id_sql() -> String {
    format!(
        r#"
        SELECT {SERVER_SELECT}
        FROM ai_mcp_server
        WHERE tenant_id = $1 AND {CATALOG_VISIBLE_FILTER}
          AND {}
          AND id = $4
          AND ($5::boolean = FALSE
               OR role_restricted = FALSE
               OR EXISTS (
                   SELECT 1 FROM ai_mcp_visibility_grant visibility_grant
                   WHERE visibility_grant.tenant_id = ai_mcp_server.tenant_id
                     AND visibility_grant.resource_id = ai_mcp_server.id
                     AND visibility_grant.role_code = ANY($6::text[])
               ))
        LIMIT 1
        "#,
        catalog_visibility_scope("$2", "$3")
    )
}

fn map_sqlx(error: sqlx::Error) -> McpServiceError {
    McpServiceError::Repository(error.to_string())
}

/// Lowercased `%keyword%` pattern for the paged list predicates.
///
/// `LIKE` metacharacters in user input are escaped so the store keyword keeps
/// the literal-substring meaning of the in-memory filters it replaces; `None`
/// leaves the keyword predicate inactive.
fn keyword_like_pattern(keyword: Option<&str>) -> Option<String> {
    keyword
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| {
            let escaped = value
                .to_lowercase()
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_");
            format!("%{escaped}%")
        })
}

/// Splits a windowed page into its rows and the `COUNT(*) OVER()` total.
///
/// The window counts the whole filtered set, so an in-range page carries the
/// exact total. A page past the end has no row to carry it and reports zero
/// here; the paged readers re-read the first row of the same query in that case
/// so `pageInfo.totalItems` never depends on the requested page.
fn map_page<T>(
    rows: Vec<sqlx::postgres::PgRow>,
    mapper: fn(&sqlx::postgres::PgRow) -> McpResult<T>,
) -> McpResult<(Vec<T>, i64)> {
    let total = match rows.first() {
        Some(row) => row
            .try_get::<i64, _>(LIST_TOTAL_SQL_COLUMN)
            .map_err(map_sqlx)?,
        None => 0,
    };
    let items = rows.iter().map(mapper).collect::<McpResult<Vec<_>>>()?;
    Ok((items, total))
}

fn resolve_entity_id(id: u64) -> i64 {
    if id == 0 {
        new_mcp_snowflake_id() as i64
    } else {
        id as i64
    }
}

fn resolve_entity_uuid(uuid: &str) -> String {
    if uuid.is_empty() {
        new_mcp_uuid()
    } else {
        uuid.to_string()
    }
}

fn read_json_string(row: &sqlx::postgres::PgRow, field: &str) -> McpResult<String> {
    json_value_to_string(
        row.try_get::<serde_json::Value, _>(field)
            .map_err(map_sqlx)?,
        field,
    )
}

fn read_optional_json_string(
    row: &sqlx::postgres::PgRow,
    field: &str,
) -> McpResult<Option<String>> {
    match row
        .try_get::<Option<serde_json::Value>, _>(field)
        .map_err(map_sqlx)?
    {
        None => Ok(None),
        Some(value) => Ok(Some(json_value_to_string(value, field)?)),
    }
}

fn bind_json_string(input: &str, field: &str) -> McpResult<serde_json::Value> {
    parse_json_value(input, field)
}

fn bind_optional_json_string(
    input: &Option<String>,
    field: &str,
) -> McpResult<Option<serde_json::Value>> {
    match input {
        None => Ok(None),
        Some(value) => Ok(Some(parse_json_value(value, field)?)),
    }
}

fn map_transport(value: &str) -> McpResult<McpTransportKind> {
    McpTransportKind::parse(value)
        .ok_or_else(|| McpServiceError::Repository(format!("invalid transport: {value}")))
}

fn map_auth(value: &str) -> McpResult<McpAuthKind> {
    McpAuthKind::parse(value)
        .ok_or_else(|| McpServiceError::Repository(format!("invalid auth_type: {value}")))
}

fn map_visibility(value: &str) -> McpResult<McpVisibility> {
    McpVisibility::parse(value)
        .ok_or_else(|| McpServiceError::Repository(format!("invalid visibility: {value}")))
}

fn map_lifecycle(value: i16) -> McpResult<McpLifecycleStatus> {
    McpLifecycleStatus::from_db_code(value)
        .ok_or_else(|| McpServiceError::Repository(format!("invalid lifecycle status: {value}")))
}

fn map_health(value: &str) -> McpResult<McpHealthStatus> {
    McpHealthStatus::parse(value)
        .ok_or_else(|| McpServiceError::Repository(format!("invalid health_status: {value}")))
}

fn map_publish_status(value: &str) -> McpResult<McpPublishStatus> {
    McpPublishStatus::parse(value)
        .ok_or_else(|| McpServiceError::Repository(format!("invalid publish_status: {value}")))
}

fn map_data_scope(value: i16) -> McpResult<McpDataScope> {
    McpDataScope::from_db_code(value)
        .ok_or_else(|| McpServiceError::Repository(format!("invalid data_scope: {value}")))
}

fn map_invocation_kind(value: &str) -> McpResult<McpInvocationKind> {
    McpInvocationKind::parse(value)
        .ok_or_else(|| McpServiceError::Repository(format!("invalid invocation_kind: {value}")))
}

fn row_to_category(row: &sqlx::postgres::PgRow) -> McpResult<McpServerCategoryRecord> {
    Ok(McpServerCategoryRecord {
        id: row.try_get::<i64, _>("id").map_err(map_sqlx)? as u64,
        uuid: row.try_get("uuid").map_err(map_sqlx)?,
        tenant_id: row.try_get::<i64, _>("tenant_id").map_err(map_sqlx)? as u64,
        organization_id: row.try_get::<i64, _>("organization_id").map_err(map_sqlx)? as u64,
        category_code: row.try_get("category_code").map_err(map_sqlx)?,
        name: row.try_get("name").map_err(map_sqlx)?,
        description: row.try_get("description").map_err(map_sqlx)?,
        parent_id: row.try_get::<i64, _>("parent_id").map_err(map_sqlx)? as u64,
        sort_order: row.try_get("sort_order").map_err(map_sqlx)?,
        icon_ref: row.try_get("icon_ref").map_err(map_sqlx)?,
        tags: string_list_from_json(read_json_string(row, "tags_json")?.as_str(), "tags_json")?,
        attributes: string_map_from_json(
            read_json_string(row, "attributes_json")?.as_str(),
            "attributes_json",
        )?,
        lifecycle_status: map_lifecycle(row.try_get("lifecycle_status").map_err(map_sqlx)?)?,
        version: row.try_get::<i64, _>("version").map_err(map_sqlx)? as u64,
        created_at: timestamp_to_rfc3339(row.try_get("created_at").map_err(map_sqlx)?),
        updated_at: timestamp_to_rfc3339(row.try_get("updated_at").map_err(map_sqlx)?),
        created_by: row.try_get::<i64, _>("created_by").map_err(map_sqlx)? as u64,
        updated_by: row.try_get::<i64, _>("updated_by").map_err(map_sqlx)? as u64,
        deleted_at: row
            .try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("deleted_at")
            .map_err(map_sqlx)?
            .map(timestamp_to_rfc3339),
    })
}

fn row_to_server(row: &sqlx::postgres::PgRow) -> McpResult<McpServerRecord> {
    Ok(McpServerRecord {
        id: row.try_get::<i64, _>("id").map_err(map_sqlx)? as u64,
        uuid: row.try_get("uuid").map_err(map_sqlx)?,
        tenant_id: row.try_get::<i64, _>("tenant_id").map_err(map_sqlx)? as u64,
        organization_id: row.try_get::<i64, _>("organization_id").map_err(map_sqlx)? as u64,
        owner_user_id: row.try_get::<i64, _>("owner_user_id").map_err(map_sqlx)? as u64,
        server_key: row.try_get("server_key").map_err(map_sqlx)?,
        name: row.try_get("name").map_err(map_sqlx)?,
        description: row.try_get("description").map_err(map_sqlx)?,
        category_id: row
            .try_get::<Option<i64>, _>("category_id")
            .map_err(map_sqlx)?
            .map(|value| value as u64),
        category_code: row.try_get("category_code").map_err(map_sqlx)?,
        transport: map_transport(
            row.try_get::<String, _>("transport")
                .map_err(map_sqlx)?
                .as_str(),
        )?,
        visibility: map_visibility(
            row.try_get::<String, _>("visibility")
                .map_err(map_sqlx)?
                .as_str(),
        )?,
        data_scope: map_data_scope(row.try_get("data_scope").map_err(map_sqlx)?)?,
        latest_connector_id: row
            .try_get::<Option<i64>, _>("latest_connector_id")
            .map_err(map_sqlx)?
            .map(|value| value as u64),
        published_connector_id: row
            .try_get::<Option<i64>, _>("published_connector_id")
            .map_err(map_sqlx)?
            .map(|value| value as u64),
        health_status: map_health(
            row.try_get::<String, _>("health_status")
                .map_err(map_sqlx)?
                .as_str(),
        )?,
        last_checked_at: row
            .try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("last_checked_at")
            .map_err(map_sqlx)?
            .map(timestamp_to_rfc3339),
        last_error_masked: row.try_get("last_error_masked").map_err(map_sqlx)?,
        lifecycle_status: map_lifecycle(row.try_get("lifecycle_status").map_err(map_sqlx)?)?,
        tags: string_list_from_json(read_json_string(row, "tags_json")?.as_str(), "tags_json")?,
        allowed_role_codes: string_list_from_json(
            read_json_string(row, "allowed_role_codes_json")?.as_str(),
            "allowed_role_codes_json",
        )?,
        icon_ref: row.try_get("icon_ref").map_err(map_sqlx)?,
        cover_ref: row.try_get("cover_ref").map_err(map_sqlx)?,
        screenshot_refs: string_list_from_json(
            read_json_string(row, "screenshot_refs")?.as_str(),
            "screenshot_refs",
        )?,
        published_at: row
            .try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("published_at")
            .map_err(map_sqlx)?
            .map(timestamp_to_rfc3339),
        deprecated_at: row
            .try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("deprecated_at")
            .map_err(map_sqlx)?
            .map(timestamp_to_rfc3339),
        version: row.try_get::<i64, _>("version").map_err(map_sqlx)? as u64,
        created_at: timestamp_to_rfc3339(row.try_get("created_at").map_err(map_sqlx)?),
        updated_at: timestamp_to_rfc3339(row.try_get("updated_at").map_err(map_sqlx)?),
        created_by: row.try_get::<i64, _>("created_by").map_err(map_sqlx)? as u64,
        updated_by: row.try_get::<i64, _>("updated_by").map_err(map_sqlx)? as u64,
        deleted_at: row
            .try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("deleted_at")
            .map_err(map_sqlx)?
            .map(timestamp_to_rfc3339),
    })
}

fn row_to_connector(row: &sqlx::postgres::PgRow) -> McpResult<McpConnectorRecord> {
    Ok(McpConnectorRecord {
        id: row.try_get::<i64, _>("id").map_err(map_sqlx)? as u64,
        uuid: row.try_get("uuid").map_err(map_sqlx)?,
        tenant_id: row.try_get::<i64, _>("tenant_id").map_err(map_sqlx)? as u64,
        organization_id: row.try_get::<i64, _>("organization_id").map_err(map_sqlx)? as u64,
        server_id: row.try_get::<i64, _>("server_id").map_err(map_sqlx)? as u64,
        connector_key: row.try_get("connector_key").map_err(map_sqlx)?,
        publish_status: map_publish_status(
            row.try_get::<String, _>("publish_status")
                .map_err(map_sqlx)?
                .as_str(),
        )?,
        transport: map_transport(
            row.try_get::<String, _>("transport")
                .map_err(map_sqlx)?
                .as_str(),
        )?,
        endpoint_url: row.try_get("endpoint_url").map_err(map_sqlx)?,
        command_ref: row.try_get("command_ref").map_err(map_sqlx)?,
        args_json: read_json_string(row, "args_json")?,
        env_schema_json: read_json_string(row, "env_schema_json")?,
        auth_type: map_auth(
            row.try_get::<String, _>("auth_type")
                .map_err(map_sqlx)?
                .as_str(),
        )?,
        secret_ref: row.try_get("secret_ref").map_err(map_sqlx)?,
        timeout_ms: row.try_get::<i32, _>("timeout_ms").map_err(map_sqlx)? as u32,
        retry_policy_json: read_json_string(row, "retry_policy_json")?,
        config_hash: row.try_get("config_hash").map_err(map_sqlx)?,
        lifecycle_status: map_lifecycle(row.try_get("lifecycle_status").map_err(map_sqlx)?)?,
        version: row.try_get::<i64, _>("version").map_err(map_sqlx)? as u64,
        created_at: timestamp_to_rfc3339(row.try_get("created_at").map_err(map_sqlx)?),
        updated_at: timestamp_to_rfc3339(row.try_get("updated_at").map_err(map_sqlx)?),
        created_by: row.try_get::<i64, _>("created_by").map_err(map_sqlx)? as u64,
        updated_by: row.try_get::<i64, _>("updated_by").map_err(map_sqlx)? as u64,
        deleted_at: row
            .try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("deleted_at")
            .map_err(map_sqlx)?
            .map(timestamp_to_rfc3339),
    })
}

fn row_to_tool(row: &sqlx::postgres::PgRow) -> McpResult<McpToolRecord> {
    Ok(McpToolRecord {
        id: row.try_get::<i64, _>("id").map_err(map_sqlx)? as u64,
        uuid: row.try_get("uuid").map_err(map_sqlx)?,
        tenant_id: row.try_get::<i64, _>("tenant_id").map_err(map_sqlx)? as u64,
        organization_id: row.try_get::<i64, _>("organization_id").map_err(map_sqlx)? as u64,
        server_id: row.try_get::<i64, _>("server_id").map_err(map_sqlx)? as u64,
        connector_id: row.try_get::<i64, _>("connector_id").map_err(map_sqlx)? as u64,
        tool_key: row.try_get("tool_key").map_err(map_sqlx)?,
        name: row.try_get("name").map_err(map_sqlx)?,
        description: row.try_get("description").map_err(map_sqlx)?,
        input_schema_json: read_json_string(row, "input_schema_json")?,
        output_schema_json: read_json_string(row, "output_schema_json")?,
        risk_level: row.try_get("risk_level").map_err(map_sqlx)?,
        requires_approval: row.try_get("requires_approval").map_err(map_sqlx)?,
        enabled: row.try_get("enabled").map_err(map_sqlx)?,
        lifecycle_status: map_lifecycle(row.try_get("lifecycle_status").map_err(map_sqlx)?)?,
        rate_limit_policy_json: read_json_string(row, "rate_limit_policy_json")?,
        schema_hash: row.try_get("schema_hash").map_err(map_sqlx)?,
        discovered_at: row
            .try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("discovered_at")
            .map_err(map_sqlx)?
            .map(timestamp_to_rfc3339),
        last_invoked_at: row
            .try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("last_invoked_at")
            .map_err(map_sqlx)?
            .map(timestamp_to_rfc3339),
        sort_weight: row.try_get("sort_weight").map_err(map_sqlx)?,
        version: row.try_get::<i64, _>("version").map_err(map_sqlx)? as u64,
        created_at: timestamp_to_rfc3339(row.try_get("created_at").map_err(map_sqlx)?),
        updated_at: timestamp_to_rfc3339(row.try_get("updated_at").map_err(map_sqlx)?),
        created_by: row.try_get::<i64, _>("created_by").map_err(map_sqlx)? as u64,
        updated_by: row.try_get::<i64, _>("updated_by").map_err(map_sqlx)? as u64,
        deleted_at: row
            .try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("deleted_at")
            .map_err(map_sqlx)?
            .map(timestamp_to_rfc3339),
    })
}

fn row_to_resource(row: &sqlx::postgres::PgRow) -> McpResult<McpResourceRecord> {
    Ok(McpResourceRecord {
        id: row.try_get::<i64, _>("id").map_err(map_sqlx)? as u64,
        uuid: row.try_get("uuid").map_err(map_sqlx)?,
        tenant_id: row.try_get::<i64, _>("tenant_id").map_err(map_sqlx)? as u64,
        organization_id: row.try_get::<i64, _>("organization_id").map_err(map_sqlx)? as u64,
        server_id: row.try_get::<i64, _>("server_id").map_err(map_sqlx)? as u64,
        connector_id: row.try_get::<i64, _>("connector_id").map_err(map_sqlx)? as u64,
        resource_key: row.try_get("resource_key").map_err(map_sqlx)?,
        uri: row.try_get("uri").map_err(map_sqlx)?,
        name: row.try_get("name").map_err(map_sqlx)?,
        description: row.try_get("description").map_err(map_sqlx)?,
        mime_type: row.try_get("mime_type").map_err(map_sqlx)?,
        enabled: row.try_get("enabled").map_err(map_sqlx)?,
        lifecycle_status: map_lifecycle(row.try_get("lifecycle_status").map_err(map_sqlx)?)?,
        discovered_at: row
            .try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("discovered_at")
            .map_err(map_sqlx)?
            .map(timestamp_to_rfc3339),
        version: row.try_get::<i64, _>("version").map_err(map_sqlx)? as u64,
        created_at: timestamp_to_rfc3339(row.try_get("created_at").map_err(map_sqlx)?),
        updated_at: timestamp_to_rfc3339(row.try_get("updated_at").map_err(map_sqlx)?),
        created_by: row.try_get::<i64, _>("created_by").map_err(map_sqlx)? as u64,
        updated_by: row.try_get::<i64, _>("updated_by").map_err(map_sqlx)? as u64,
        deleted_at: row
            .try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("deleted_at")
            .map_err(map_sqlx)?
            .map(timestamp_to_rfc3339),
    })
}

fn row_to_prompt(row: &sqlx::postgres::PgRow) -> McpResult<McpPromptRecord> {
    Ok(McpPromptRecord {
        id: row.try_get::<i64, _>("id").map_err(map_sqlx)? as u64,
        uuid: row.try_get("uuid").map_err(map_sqlx)?,
        tenant_id: row.try_get::<i64, _>("tenant_id").map_err(map_sqlx)? as u64,
        organization_id: row.try_get::<i64, _>("organization_id").map_err(map_sqlx)? as u64,
        server_id: row.try_get::<i64, _>("server_id").map_err(map_sqlx)? as u64,
        connector_id: row.try_get::<i64, _>("connector_id").map_err(map_sqlx)? as u64,
        prompt_key: row.try_get("prompt_key").map_err(map_sqlx)?,
        name: row.try_get("name").map_err(map_sqlx)?,
        description: row.try_get("description").map_err(map_sqlx)?,
        arguments_schema_json: read_json_string(row, "arguments_schema_json")?,
        enabled: row.try_get("enabled").map_err(map_sqlx)?,
        lifecycle_status: map_lifecycle(row.try_get("lifecycle_status").map_err(map_sqlx)?)?,
        discovered_at: row
            .try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("discovered_at")
            .map_err(map_sqlx)?
            .map(timestamp_to_rfc3339),
        version: row.try_get::<i64, _>("version").map_err(map_sqlx)? as u64,
        created_at: timestamp_to_rfc3339(row.try_get("created_at").map_err(map_sqlx)?),
        updated_at: timestamp_to_rfc3339(row.try_get("updated_at").map_err(map_sqlx)?),
        created_by: row.try_get::<i64, _>("created_by").map_err(map_sqlx)? as u64,
        updated_by: row.try_get::<i64, _>("updated_by").map_err(map_sqlx)? as u64,
        deleted_at: row
            .try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("deleted_at")
            .map_err(map_sqlx)?
            .map(timestamp_to_rfc3339),
    })
}

fn row_to_invocation(row: &sqlx::postgres::PgRow) -> McpResult<McpInvocationRecord> {
    Ok(McpInvocationRecord {
        id: row.try_get::<i64, _>("id").map_err(map_sqlx)? as u64,
        uuid: row.try_get("uuid").map_err(map_sqlx)?,
        tenant_id: row.try_get::<i64, _>("tenant_id").map_err(map_sqlx)? as u64,
        organization_id: row.try_get::<i64, _>("organization_id").map_err(map_sqlx)? as u64,
        user_id: row.try_get::<i64, _>("user_id").map_err(map_sqlx)? as u64,
        server_id: row.try_get::<i64, _>("server_id").map_err(map_sqlx)? as u64,
        connector_id: row
            .try_get::<Option<i64>, _>("connector_id")
            .map_err(map_sqlx)?
            .map(|value| value as u64),
        invocation_kind: map_invocation_kind(
            row.try_get::<String, _>("invocation_kind")
                .map_err(map_sqlx)?
                .as_str(),
        )?,
        target_key: row.try_get("target_key").map_err(map_sqlx)?,
        request_id: row.try_get("request_id").map_err(map_sqlx)?,
        trace_id: row.try_get("trace_id").map_err(map_sqlx)?,
        idempotency_key: row.try_get("idempotency_key").map_err(map_sqlx)?,
        request_json: read_json_string(row, "request_json")?,
        response_json: read_optional_json_string(row, "response_json")?,
        status: row.try_get("status").map_err(map_sqlx)?,
        error_message: row.try_get("error_message").map_err(map_sqlx)?,
        duration_ms: row
            .try_get::<Option<i32>, _>("duration_ms")
            .map_err(map_sqlx)?
            .map(|value| value as u32),
        invoked_at: timestamp_to_rfc3339(row.try_get("invoked_at").map_err(map_sqlx)?),
        created_at: timestamp_to_rfc3339(row.try_get("created_at").map_err(map_sqlx)?),
    })
}

/// Reads a passthrough JSONB column of a catalog row.
///
/// A column that fails to decode degrades to `None` (and then to the field's
/// empty shape) instead of failing the marketplace read: the catalog is display
/// data, so one malformed JSON payload must not blank the whole market.
fn read_catalog_json(row: &sqlx::postgres::PgRow, field: &str) -> Option<serde_json::Value> {
    row.try_get::<Option<serde_json::Value>, _>(field)
        .ok()
        .flatten()
}

/// Free-form JSON object field: an absent or non-object column becomes `{}`.
fn json_object_or_empty(value: Option<serde_json::Value>) -> serde_json::Value {
    match value {
        Some(serde_json::Value::Object(map)) => serde_json::Value::Object(map),
        _ => serde_json::Value::Object(serde_json::Map::new()),
    }
}

/// Free-form JSON array field: an absent or non-array column becomes `[]`.
fn json_array_or_empty(value: Option<serde_json::Value>) -> serde_json::Value {
    match value {
        Some(serde_json::Value::Array(items)) => serde_json::Value::Array(items),
        _ => serde_json::Value::Array(Vec::new()),
    }
}

/// String-list field: non-string items are dropped rather than failing the read.
fn string_list_or_empty(value: Option<serde_json::Value>) -> Vec<String> {
    match value {
        Some(serde_json::Value::Array(items)) => items
            .into_iter()
            .filter_map(|item| match item {
                serde_json::Value::String(text) => Some(text),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// Catalog mount transport: an unrecognized stored value falls back to the
/// default `streamable-http` mount instead of failing the marketplace read.
fn map_catalog_transport(value: &str) -> McpTransportKind {
    McpTransportKind::parse(value).unwrap_or(McpTransportKind::StreamableHttp)
}

/// Maps one `ai_mcp_catalog_entry` row. The nested `servers` and `prompts`
/// start empty: they are filled by [`assemble_catalog_entries`] from the two
/// batched child queries of the page.
fn row_to_catalog_entry(row: &sqlx::postgres::PgRow) -> McpResult<McpCatalogEntryRecord> {
    Ok(McpCatalogEntryRecord {
        id: row.try_get::<i64, _>("id").map_err(map_sqlx)? as u64,
        uuid: row.try_get("uuid").map_err(map_sqlx)?,
        tenant_id: row.try_get::<i64, _>("tenant_id").map_err(map_sqlx)? as u64,
        organization_id: row.try_get::<i64, _>("organization_id").map_err(map_sqlx)? as u64,
        entry_key: row.try_get("entry_key").map_err(map_sqlx)?,
        name: row.try_get("name").map_err(map_sqlx)?,
        vendor: row.try_get("vendor").map_err(map_sqlx)?,
        category_code: row.try_get("category_code").map_err(map_sqlx)?,
        category_name: row.try_get("category_name").map_err(map_sqlx)?,
        icon_ref: row.try_get("icon_ref").map_err(map_sqlx)?,
        homepage: row.try_get("homepage").map_err(map_sqlx)?,
        summary: row.try_get("summary").map_err(map_sqlx)?,
        description: row.try_get("description").map_err(map_sqlx)?,
        tags: string_list_or_empty(read_catalog_json(row, "tags_json")),
        auth: json_object_or_empty(read_catalog_json(row, "auth_json")),
        prompt_variables: json_array_or_empty(read_catalog_json(row, "prompt_variables_json")),
        featured: row.try_get("featured").map_err(map_sqlx)?,
        published: row.try_get("published").map_err(map_sqlx)?,
        sort_order: row.try_get("sort_order").map_err(map_sqlx)?,
        lifecycle_status: map_lifecycle(row.try_get("lifecycle_status").map_err(map_sqlx)?)?,
        version: row.try_get::<i64, _>("version").map_err(map_sqlx)? as u64,
        created_at: timestamp_to_rfc3339(row.try_get("created_at").map_err(map_sqlx)?),
        updated_at: timestamp_to_rfc3339(row.try_get("updated_at").map_err(map_sqlx)?),
        created_by: row.try_get::<i64, _>("created_by").map_err(map_sqlx)? as u64,
        updated_by: row.try_get::<i64, _>("updated_by").map_err(map_sqlx)? as u64,
        servers: Vec::new(),
        prompts: Vec::new(),
    })
}

/// Maps one catalog server mount row, keeping its owning entry id for the
/// in-memory nesting step.
fn row_to_catalog_server(row: &sqlx::postgres::PgRow) -> McpResult<(u64, McpCatalogServerRecord)> {
    let entry_id = row.try_get::<i64, _>("entry_id").map_err(map_sqlx)? as u64;
    let transport = row
        .try_get::<String, _>("transport")
        .map_err(map_sqlx)?
        .to_string();
    Ok((
        entry_id,
        McpCatalogServerRecord {
            server_key: row.try_get("server_key").map_err(map_sqlx)?,
            server_name: row.try_get("server_name").map_err(map_sqlx)?,
            url: row.try_get("url").map_err(map_sqlx)?,
            transport: map_catalog_transport(transport.as_str()),
            command: row.try_get("command_ref").map_err(map_sqlx)?,
            args: json_array_or_empty(read_catalog_json(row, "args_json")),
            headers: json_object_or_empty(read_catalog_json(row, "headers_json")),
            env: json_object_or_empty(read_catalog_json(row, "env_json")),
            oauth_resource: row.try_get("oauth_resource").map_err(map_sqlx)?,
            oauth_token_env: row.try_get("oauth_token_env").map_err(map_sqlx)?,
            credential_bindings: json_object_or_empty(read_catalog_json(
                row,
                "credential_bindings_json",
            )),
            header_credential_bindings: json_object_or_empty(read_catalog_json(
                row,
                "header_credential_bindings_json",
            )),
            sort_order: row.try_get("sort_order").map_err(map_sqlx)?,
        },
    ))
}

/// Maps one guided prompt row, keeping its owning entry id for the in-memory
/// nesting step.
fn row_to_catalog_prompt(row: &sqlx::postgres::PgRow) -> McpResult<(u64, McpCatalogPromptRecord)> {
    let entry_id = row.try_get::<i64, _>("entry_id").map_err(map_sqlx)? as u64;
    Ok((
        entry_id,
        McpCatalogPromptRecord {
            prompt_key: row.try_get("prompt_key").map_err(map_sqlx)?,
            server_key: row.try_get("server_key").map_err(map_sqlx)?,
            title: row.try_get("title").map_err(map_sqlx)?,
            text: row.try_get("text").map_err(map_sqlx)?,
            sort_order: row.try_get("sort_order").map_err(map_sqlx)?,
        },
    ))
}

/// Nests the page's server mounts and prompts under their entries.
///
/// `servers` and `prompts` carry the owning entry id from the two batched child
/// queries; a child whose entry is not part of the page (a row deleted between
/// the statements) is dropped instead of inventing an entry. Entry order is the
/// page order, and each child list keeps the SQL order of its query.
fn assemble_catalog_entries(
    entries: Vec<McpCatalogEntryRecord>,
    servers: Vec<(u64, McpCatalogServerRecord)>,
    prompts: Vec<(u64, McpCatalogPromptRecord)>,
) -> Vec<McpCatalogEntryRecord> {
    let mut servers_by_entry: HashMap<u64, Vec<McpCatalogServerRecord>> = HashMap::new();
    for (entry_id, server) in servers {
        servers_by_entry.entry(entry_id).or_default().push(server);
    }
    let mut prompts_by_entry: HashMap<u64, Vec<McpCatalogPromptRecord>> = HashMap::new();
    for (entry_id, prompt) in prompts {
        prompts_by_entry.entry(entry_id).or_default().push(prompt);
    }
    entries
        .into_iter()
        .map(|mut entry| {
            entry.servers = servers_by_entry.remove(&entry.id).unwrap_or_default();
            entry.prompts = prompts_by_entry.remove(&entry.id).unwrap_or_default();
            entry
        })
        .collect()
}

/// Loads the server mounts of every entry id of one page in a single statement.
async fn load_catalog_servers(
    pool: &PgPool,
    tenant_id: u64,
    entry_ids: &[i64],
) -> McpResult<Vec<(u64, McpCatalogServerRecord)>> {
    if entry_ids.is_empty() {
        return Ok(Vec::new());
    }
    let rows = sqlx::query(CATALOG_ENTRY_SERVERS_SQL)
        .bind(tenant_id as i64)
        .bind(entry_ids.to_vec())
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    rows.iter().map(row_to_catalog_server).collect()
}

/// Loads the guided prompts of every entry id of one page in a single statement.
async fn load_catalog_prompts(
    pool: &PgPool,
    tenant_id: u64,
    entry_ids: &[i64],
) -> McpResult<Vec<(u64, McpCatalogPromptRecord)>> {
    if entry_ids.is_empty() {
        return Ok(Vec::new());
    }
    let rows = sqlx::query(CATALOG_ENTRY_PROMPTS_SQL)
        .bind(tenant_id as i64)
        .bind(entry_ids.to_vec())
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    rows.iter().map(row_to_catalog_prompt).collect()
}

pub async fn list_categories(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
) -> McpResult<Vec<McpServerCategoryRecord>> {
    let query = format!(
        r#"
        SELECT {CATEGORY_SELECT}
        FROM ai_mcp_server_category
        WHERE tenant_id = $1 AND organization_id = $2
          AND {ACTIVE_ENTITY_FILTER}
        ORDER BY sort_order ASC, created_at DESC, id DESC
        "#
    );
    let rows = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(organization_id as i64)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    rows.iter().map(row_to_category).collect()
}

/// Catalog-visible categories: only `active` rows, in registry order.
///
/// Mirrors [`list_catalog_servers`] on the same table family: the marketplace
/// offers the taxonomy a visitor can file against, while draft, disabled and
/// archived categories stay admin-only through [`ACTIVE_ENTITY_FILTER`].
pub async fn list_catalog_categories(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
) -> McpResult<Vec<McpServerCategoryRecord>> {
    let query = format!(
        r#"
        SELECT {CATEGORY_SELECT}
        FROM ai_mcp_server_category
        WHERE tenant_id = $1 AND organization_id = $2
          AND {CATALOG_VISIBLE_FILTER}
        ORDER BY sort_order ASC, category_code ASC
        "#
    );
    let rows = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(organization_id as i64)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    rows.iter().map(row_to_category).collect()
}

/// Admin category page: the store applies the category selector, the keyword
/// and the page window, and returns the filtered total with the rows.
pub async fn list_categories_page(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    filter: &CatalogViewFilter,
    keyword: Option<&str>,
    lifecycle_status: Option<McpLifecycleStatus>,
    limit: i64,
    offset: i64,
) -> McpResult<(Vec<McpServerCategoryRecord>, i64)> {
    let lifecycle_code = lifecycle_status.map(|status| status.as_db_code());
    let rows = sqlx::query(CATEGORY_PAGE_SQL)
        .bind(tenant_id as i64)
        .bind(filter.category_code())
        .bind(keyword_like_pattern(keyword))
        .bind(lifecycle_code)
        .bind(limit)
        .bind(offset)
        .bind(organization_id as i64)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    let (items, mut total) = map_page(rows, row_to_category)?;
    if items.is_empty() && offset > 0 {
        total = sqlx::query(CATEGORY_PAGE_SQL)
            .bind(tenant_id as i64)
            .bind(filter.category_code())
            .bind(keyword_like_pattern(keyword))
            .bind(lifecycle_code)
            .bind(1_i64)
            .bind(0_i64)
            .bind(organization_id as i64)
            .fetch_optional(pool)
            .await
            .map_err(map_sqlx)?
            .map(|row| row.try_get::<i64, _>(LIST_TOTAL_SQL_COLUMN))
            .transpose()
            .map_err(map_sqlx)?
            .unwrap_or(0);
    }
    Ok((items, total))
}

/// Catalog-visible category page: same filters and window, restricted to the
/// marketplace taxonomy by [`CATALOG_VISIBLE_FILTER`].
pub async fn list_catalog_categories_page(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    filter: &CatalogViewFilter,
    keyword: Option<&str>,
    limit: i64,
    offset: i64,
) -> McpResult<(Vec<McpServerCategoryRecord>, i64)> {
    let rows = sqlx::query(CATALOG_CATEGORY_PAGE_SQL)
        .bind(tenant_id as i64)
        .bind(filter.category_code())
        .bind(keyword_like_pattern(keyword))
        .bind(limit)
        .bind(offset)
        .bind(organization_id as i64)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    let (items, mut total) = map_page(rows, row_to_category)?;
    if items.is_empty() && offset > 0 {
        total = sqlx::query(CATALOG_CATEGORY_PAGE_SQL)
            .bind(tenant_id as i64)
            .bind(filter.category_code())
            .bind(keyword_like_pattern(keyword))
            .bind(1_i64)
            .bind(0_i64)
            .bind(organization_id as i64)
            .fetch_optional(pool)
            .await
            .map_err(map_sqlx)?
            .map(|row| row.try_get::<i64, _>(LIST_TOTAL_SQL_COLUMN))
            .transpose()
            .map_err(map_sqlx)?
            .unwrap_or(0);
    }
    Ok((items, total))
}

pub async fn get_category(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    category_code: &str,
) -> McpResult<McpServerCategoryRecord> {
    let query = format!(
        r#"
        SELECT {CATEGORY_SELECT}
        FROM ai_mcp_server_category
        WHERE tenant_id = $1 AND organization_id = $3
          AND category_code = $2 AND deleted_at IS NULL
        LIMIT 1
        "#
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(category_code)
        .bind(organization_id as i64)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    row.as_ref()
        .map(row_to_category)
        .transpose()?
        .ok_or_else(|| McpServiceError::NotFound(category_code.to_string()))
}

pub async fn upsert_category(
    pool: &PgPool,
    record: McpServerCategoryRecord,
) -> McpResult<McpServerCategoryRecord> {
    let id = resolve_entity_id(record.id);
    let uuid = resolve_entity_uuid(&record.uuid);
    let tags_json = bind_json_string(&string_list_to_json(&record.tags, "tags")?, "tags_json")?;
    let attributes_json = bind_json_string(
        &string_map_to_json(&record.attributes, "attributes")?,
        "attributes_json",
    )?;
    let query = format!(
        r#"
        INSERT INTO ai_mcp_server_category (
            id, uuid, tenant_id, organization_id, category_code, name, description, parent_id,
            sort_order, icon_ref, tags_json, attributes_json, lifecycle_status, version,
            created_by, updated_by
        ) VALUES (
            $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16
        )
        ON CONFLICT (tenant_id, organization_id, category_code) DO UPDATE SET
            organization_id = EXCLUDED.organization_id,
            name = EXCLUDED.name,
            description = EXCLUDED.description,
            parent_id = EXCLUDED.parent_id,
            sort_order = EXCLUDED.sort_order,
            icon_ref = EXCLUDED.icon_ref,
            tags_json = EXCLUDED.tags_json,
            attributes_json = EXCLUDED.attributes_json,
            lifecycle_status = EXCLUDED.lifecycle_status,
            version = ai_mcp_server_category.version + 1,
            updated_by = EXCLUDED.updated_by,
            updated_at = CURRENT_TIMESTAMP,
            deleted_at = NULL
        RETURNING {CATEGORY_SELECT}
        "#
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(id)
        .bind(uuid)
        .bind(record.tenant_id as i64)
        .bind(record.organization_id as i64)
        .bind(&record.category_code)
        .bind(&record.name)
        .bind(&record.description)
        .bind(record.parent_id as i64)
        .bind(record.sort_order)
        .bind(&record.icon_ref)
        .bind(tags_json)
        .bind(attributes_json)
        .bind(record.lifecycle_status.as_db_code())
        .bind(record.version as i64)
        .bind(record.created_by as i64)
        .bind(record.updated_by as i64)
        .fetch_one(pool)
        .await
        .map_err(map_sqlx)?;
    row_to_category(&row)
}

pub async fn delete_category(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    category_code: &str,
) -> McpResult<McpServerCategoryRecord> {
    let query = format!(
        r#"
        UPDATE ai_mcp_server_category
        SET lifecycle_status = 4,
            deleted_at = CURRENT_TIMESTAMP,
            version = version + 1,
            updated_at = CURRENT_TIMESTAMP
        WHERE tenant_id = $1 AND organization_id = $3
          AND category_code = $2 AND deleted_at IS NULL
        RETURNING {CATEGORY_SELECT}
        "#
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(category_code)
        .bind(organization_id as i64)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    row.as_ref()
        .map(row_to_category)
        .transpose()?
        .ok_or_else(|| McpServiceError::NotFound(category_code.to_string()))
}

/// Renumbers one sibling group in a single statement.
///
/// `orders` is the complete `(category_id, sort_order)` set the service already
/// computed from the moved sibling list, so the store only applies it. A
/// missing row leaves `rows_affected` short and the move fails instead of
/// persisting a partial order.
pub async fn apply_category_order(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    orders: &[(u64, i32)],
) -> McpResult<()> {
    if orders.is_empty() {
        return Ok(());
    }
    let ids = orders.iter().map(|(id, _)| *id as i64).collect::<Vec<_>>();
    let sort_orders = orders.iter().map(|(_, order)| *order).collect::<Vec<_>>();
    let result = sqlx::query(
        r#"
        WITH ordered AS (
            SELECT *
            FROM unnest($2::bigint[], $3::integer[]) AS entries(category_id, sort_order)
        )
        UPDATE ai_mcp_server_category AS category
        SET sort_order = ordered.sort_order,
            version = category.version + 1,
            updated_at = CURRENT_TIMESTAMP
        FROM ordered
        WHERE category.tenant_id = $1
          AND category.organization_id = $4
          AND category.id = ordered.category_id
          AND category.deleted_at IS NULL
        "#,
    )
    .bind(tenant_id as i64)
    .bind(ids)
    .bind(sort_orders)
    .bind(organization_id as i64)
    .execute(pool)
    .await
    .map_err(map_sqlx)?;
    let expected = u64::try_from(orders.len()).unwrap_or(u64::MAX);
    if result.rows_affected() != expected {
        return Err(McpServiceError::NotFound(
            "one or more sibling categories no longer exist".to_string(),
        ));
    }
    Ok(())
}

/// Published catalog entry page for the application marketplace.
///
/// The store applies the keyword, the category filter and the page window and
/// returns the filtered total with the page rows; the server mounts and prompts
/// of the whole page are then read with one statement each and nested in
/// memory, so a page of `n` entries costs three queries instead of `2n + 1`.
/// The list serves what the market publishes through the declared read-only
/// base-data fallback: own organization entries plus unshadowed tenant-global
/// entries for an organization login, or only tenant-global entries for a
/// `TENANT` login.
pub async fn list_catalog_entries(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    keyword: Option<&str>,
    category_code: Option<&str>,
    limit: i64,
    offset: i64,
) -> McpResult<(Vec<McpCatalogEntryRecord>, i64)> {
    let rows = sqlx::query(CATALOG_ENTRY_PAGE_SQL)
        .bind(tenant_id as i64)
        .bind(organization_id as i64)
        .bind(category_code)
        .bind(keyword_like_pattern(keyword))
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    let (items, mut total) = map_page(rows, row_to_catalog_entry)?;
    if items.is_empty() && offset > 0 {
        total = sqlx::query(CATALOG_ENTRY_PAGE_SQL)
            .bind(tenant_id as i64)
            .bind(organization_id as i64)
            .bind(category_code)
            .bind(keyword_like_pattern(keyword))
            .bind(1_i64)
            .bind(0_i64)
            .fetch_optional(pool)
            .await
            .map_err(map_sqlx)?
            .map(|row| row.try_get::<i64, _>(LIST_TOTAL_SQL_COLUMN))
            .transpose()
            .map_err(map_sqlx)?
            .unwrap_or(0);
    }
    let entry_ids = items.iter().map(|item| item.id as i64).collect::<Vec<_>>();
    let servers = load_catalog_servers(pool, tenant_id, &entry_ids).await?;
    let prompts = load_catalog_prompts(pool, tenant_id, &entry_ids).await?;
    Ok((assemble_catalog_entries(items, servers, prompts), total))
}

/// One catalog entry by key, nested with its server mounts and prompts.
///
/// Shares the published gate with [`list_catalog_entries`] and resolves the
/// declared organization-tier-first base-data fallback; `None` reports a key
/// the caller's resolved scope does not hold.
pub async fn get_catalog_entry(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    entry_key: &str,
) -> McpResult<Option<McpCatalogEntryRecord>> {
    let query = catalog_entry_get_sql();
    let row = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(organization_id as i64)
        .bind(entry_key)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    let Some(entry) = row.as_ref().map(row_to_catalog_entry).transpose()? else {
        return Ok(None);
    };
    let entry_ids = [entry.id as i64];
    let servers = load_catalog_servers(pool, tenant_id, &entry_ids).await?;
    let prompts = load_catalog_prompts(pool, tenant_id, &entry_ids).await?;
    let mut assembled = assemble_catalog_entries(vec![entry], servers, prompts);
    Ok(assembled.pop())
}

/// Every published catalog entry of one tenant, nested with its server mounts
/// and prompts.
///
/// One fill statement plus the two batched child statements of the whole entry
/// set: the snapshot read costs three statements instead of the three per page
/// the paged path runs, and its order is the catalog order the pages report.
pub async fn load_catalog_entries(
    pool: &PgPool,
    tenant_id: u64,
) -> McpResult<Vec<McpCatalogEntryRecord>> {
    let rows = sqlx::query(CATALOG_ENTRY_FILL_SQL)
        .bind(tenant_id as i64)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    let entries = rows
        .iter()
        .map(row_to_catalog_entry)
        .collect::<McpResult<Vec<_>>>()?;
    let entry_ids = entries
        .iter()
        .map(|entry| entry.id as i64)
        .collect::<Vec<_>>();
    let servers = load_catalog_servers(pool, tenant_id, &entry_ids).await?;
    let prompts = load_catalog_prompts(pool, tenant_id, &entry_ids).await?;
    Ok(assemble_catalog_entries(entries, servers, prompts))
}

/// Metric label of the process-wide connector catalog cache.
pub const MCP_CATALOG_CACHE_LABEL: &str = "mcp.catalog";

/// Prefix of the refresh cadence variable, `SDKWORK_MCP`, so
/// [`CatalogRefreshConfig::from_env`] reads
/// `SDKWORK_MCP_CATALOG_REFRESH_SECONDS`.
pub const MCP_CATALOG_REFRESH_ENV_PREFIX: &str = "SDKWORK_MCP";

/// Refresh cadence when the environment says nothing: one refill per 30
/// seconds.
pub const MCP_CATALOG_REFRESH_DEFAULT_SECONDS: u64 = 30;

/// The process-wide connector catalog snapshot.
pub type McpCatalogCache = Arc<CatalogCache<McpCatalogSnapshot>>;

/// Refresher that keeps [`McpCatalogCache`] warm.
pub type McpCatalogRefresher = CatalogRefresher<McpCatalogSnapshot, McpCatalogLoader>;

/// Builds [`McpCatalogSnapshot`] from the catalog statements.
///
/// The marketplace catalog is a seeded set of a handful of entries, so one
/// refill reads the whole catalog in three statements and costs milliseconds.
pub struct McpCatalogLoader {
    pool: PgPool,
    tenant_id: u64,
    generation: AtomicU64,
}

impl McpCatalogLoader {
    /// Fill the snapshot for one tenant.
    pub fn new(pool: PgPool, tenant_id: u64) -> Self {
        Self {
            pool,
            tenant_id,
            generation: AtomicU64::new(0),
        }
    }
}

#[async_trait::async_trait]
impl CatalogLoader for McpCatalogLoader {
    type Item = McpCatalogSnapshot;

    /// The canonical schema keeps no catalog generation row, so every tick
    /// refills; a refill is three small indexed reads.
    async fn probe(&self) -> Result<Option<u64>, String> {
        Ok(None)
    }

    async fn fill(&self) -> Result<(u64, Self::Item), String> {
        let entries = load_catalog_entries(&self.pool, self.tenant_id)
            .await
            .map_err(|error| error.to_string())?;
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        Ok((
            generation,
            McpCatalogSnapshot::new(self.tenant_id, entries, generation),
        ))
    }
}

/// Refresh cadence for the connector catalog cache.
pub fn mcp_catalog_refresh_config() -> CatalogRefreshConfig {
    CatalogRefreshConfig::from_env(
        MCP_CATALOG_REFRESH_ENV_PREFIX,
        MCP_CATALOG_REFRESH_DEFAULT_SECONDS,
    )
}

/// Build one cache + refresher pair for `tenant_id`.
///
/// The caller starts the refresher once a Tokio runtime is available
/// (`CatalogRefresher::start` warms the snapshot and then runs the timer); until
/// the first fill publishes, the catalog reads keep using the page statement.
pub fn build_mcp_catalog_cache(
    pool: &PgPool,
    tenant_id: u64,
) -> (McpCatalogCache, Arc<McpCatalogRefresher>) {
    let cache = Arc::new(CatalogCache::new(MCP_CATALOG_CACHE_LABEL));
    let loader = Arc::new(McpCatalogLoader::new(pool.clone(), tenant_id));
    let refresher = Arc::new(CatalogRefresher::new(
        cache.clone(),
        loader,
        mcp_catalog_refresh_config(),
    ));
    (cache, refresher)
}

pub async fn list_servers(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
) -> McpResult<Vec<McpServerRecord>> {
    let query = format!(
        r#"
        SELECT {SERVER_SELECT}
        FROM ai_mcp_server
        WHERE tenant_id = $1 AND organization_id = $2 AND {ACTIVE_ENTITY_FILTER}
        ORDER BY created_at DESC, id DESC
        "#
    );
    let rows = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(organization_id as i64)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    rows.iter().map(row_to_server).collect()
}

/// Catalog-visible servers for one caller: the lifecycle gate plus the
/// visibility scope (see [`catalog_visibility_scope`]).
///
/// `$1` is the tenant, `$2` the caller's organization id and `$3` the caller's
/// user id.
pub async fn list_catalog_servers(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    user_id: u64,
    visibility: &VisibilityFilter,
) -> McpResult<Vec<McpServerRecord>> {
    let query = format!(
        r#"
        SELECT {SERVER_SELECT}
        FROM ai_mcp_server
        WHERE tenant_id = $1 AND {CATALOG_VISIBLE_FILTER}
          AND {}
          AND ($4::boolean = FALSE
               OR role_restricted = FALSE
               OR EXISTS (
                   SELECT 1 FROM ai_mcp_visibility_grant visibility_grant
                   WHERE visibility_grant.tenant_id = ai_mcp_server.tenant_id
                     AND visibility_grant.resource_id = ai_mcp_server.id
                     AND visibility_grant.role_code = ANY($5::text[])
               ))
        ORDER BY updated_at DESC, server_key ASC
        "#,
        catalog_visibility_scope("$2", "$3")
    );
    let rows = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(organization_id as i64)
        .bind(user_id as i64)
        .bind(visibility.is_enabled())
        .bind(visibility.viewer().role_codes().to_vec())
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    rows.iter().map(row_to_server).collect()
}

/// Admin server page: the store applies the catalog view, the keyword and the
/// page window, and returns the filtered total with the rows.
pub async fn list_servers_page(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    filter: &CatalogViewFilter,
    keyword: Option<&str>,
    lifecycle_status: Option<McpLifecycleStatus>,
    limit: i64,
    offset: i64,
) -> McpResult<(Vec<McpServerRecord>, i64)> {
    let lifecycle_code = lifecycle_status.map(|status| status.as_db_code());
    let rows = sqlx::query(SERVER_PAGE_SQL)
        .bind(tenant_id as i64)
        .bind(filter.category_code())
        .bind(filter.role_codes().to_vec())
        .bind(keyword_like_pattern(keyword))
        .bind(lifecycle_code)
        .bind(limit)
        .bind(offset)
        .bind(organization_id as i64)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    let (items, mut total) = map_page(rows, row_to_server)?;
    if items.is_empty() && offset > 0 {
        total = sqlx::query(SERVER_PAGE_SQL)
            .bind(tenant_id as i64)
            .bind(filter.category_code())
            .bind(filter.role_codes().to_vec())
            .bind(keyword_like_pattern(keyword))
            .bind(lifecycle_code)
            .bind(1_i64)
            .bind(0_i64)
            .bind(organization_id as i64)
            .fetch_optional(pool)
            .await
            .map_err(map_sqlx)?
            .map(|row| row.try_get::<i64, _>(LIST_TOTAL_SQL_COLUMN))
            .transpose()
            .map_err(map_sqlx)?
            .unwrap_or(0);
    }
    Ok((items, total))
}

pub async fn list_public_servers_page(
    pool: &PgPool,
    tenant_id: u64,
    filter: &CatalogViewFilter,
    keyword: Option<&str>,
    limit: i64,
    offset: i64,
) -> McpResult<(Vec<McpServerRecord>, i64)> {
    let rows = sqlx::query(PUBLIC_SERVER_PAGE_SQL)
        .bind(tenant_id as i64)
        .bind(filter.category_code())
        .bind(filter.role_codes().to_vec())
        .bind(keyword_like_pattern(keyword))
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    let (items, mut total) = map_page(rows, row_to_server)?;
    if items.is_empty() && offset > 0 {
        total = sqlx::query(PUBLIC_SERVER_PAGE_SQL)
            .bind(tenant_id as i64)
            .bind(filter.category_code())
            .bind(filter.role_codes().to_vec())
            .bind(keyword_like_pattern(keyword))
            .bind(1_i64)
            .bind(0_i64)
            .fetch_optional(pool)
            .await
            .map_err(map_sqlx)?
            .map(|row| row.try_get::<i64, _>(LIST_TOTAL_SQL_COLUMN))
            .transpose()
            .map_err(map_sqlx)?
            .unwrap_or(0);
    }
    Ok((items, total))
}

/// Reads one `COUNT(*)` column of the summary row as an unsigned counter.
fn summary_count(row: &sqlx::postgres::PgRow, column: &str) -> McpResult<u64> {
    let value = row.try_get::<i64, _>(column).map_err(map_sqlx)?;
    u64::try_from(value).map_err(|_| {
        McpServiceError::Repository(format!(
            "server summary {column} must be a non-negative count"
        ))
    })
}

/// Admin server summary: aggregates every row matching the list filters and
/// the caller's resolved tenant/organization scope in one statement. The page
/// window of [`list_servers_page`] is intentionally absent, so `total` equals
/// the list's `total` for the same filters no matter which page a caller read.
pub async fn summarize_servers(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    filter: &CatalogViewFilter,
    keyword: Option<&str>,
    lifecycle_status: Option<McpLifecycleStatus>,
) -> McpResult<McpServerSummary> {
    let lifecycle_code = lifecycle_status.map(|status| status.as_db_code());
    let row = sqlx::query(SERVER_SUMMARY_SQL)
        .bind(tenant_id as i64)
        .bind(filter.category_code())
        .bind(filter.role_codes().to_vec())
        .bind(keyword_like_pattern(keyword))
        .bind(lifecycle_code)
        .bind(organization_id as i64)
        .fetch_one(pool)
        .await
        .map_err(map_sqlx)?;
    Ok(McpServerSummary {
        total: summary_count(&row, "total")?,
        active: summary_count(&row, "active")?,
        disabled: summary_count(&row, "disabled")?,
    })
}

/// Tenant-wide bulk server status flip in one statement; returns the moved
/// row count. The caller has already paired source/target through
/// [`McpLifecycleStatus::bulk_source_status`].
pub async fn set_servers_status(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    source_status: McpLifecycleStatus,
    target_status: McpLifecycleStatus,
    category_code: Option<&str>,
) -> McpResult<u64> {
    let result = sqlx::query(SERVER_SET_STATUS_SQL)
        .bind(tenant_id as i64)
        .bind(source_status.as_db_code())
        .bind(target_status.as_db_code())
        .bind(normalize_category_filter(category_code))
        .bind(organization_id as i64)
        .execute(pool)
        .await
        .map_err(map_sqlx)?;
    Ok(result.rows_affected())
}

/// Tenant-wide bulk category status flip in one statement, scoped to the
/// caller's own tenant rows; returns the moved row count.
pub async fn set_categories_status(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    source_status: McpLifecycleStatus,
    target_status: McpLifecycleStatus,
) -> McpResult<u64> {
    let result = sqlx::query(CATEGORY_SET_STATUS_SQL)
        .bind(tenant_id as i64)
        .bind(source_status.as_db_code())
        .bind(target_status.as_db_code())
        .bind(organization_id as i64)
        .execute(pool)
        .await
        .map_err(map_sqlx)?;
    Ok(result.rows_affected())
}

/// Catalog-visible server page: same filters and window, restricted to
/// [`CATALOG_VISIBLE_FILTER`] and the caller's visibility scope.
pub async fn list_catalog_servers_page(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    user_id: u64,
    filter: &CatalogViewFilter,
    keyword: Option<&str>,
    limit: i64,
    offset: i64,
    visibility: &VisibilityFilter,
) -> McpResult<(Vec<McpServerRecord>, i64)> {
    let rows = sqlx::query(CATALOG_SERVER_PAGE_SQL)
        .bind(tenant_id as i64)
        .bind(organization_id as i64)
        .bind(user_id as i64)
        .bind(filter.category_code())
        .bind(visibility.is_enabled())
        .bind(visibility.viewer().role_codes().to_vec())
        .bind(keyword_like_pattern(keyword))
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    let (items, mut total) = map_page(rows, row_to_server)?;
    if items.is_empty() && offset > 0 {
        total = sqlx::query(CATALOG_SERVER_PAGE_SQL)
            .bind(tenant_id as i64)
            .bind(organization_id as i64)
            .bind(user_id as i64)
            .bind(filter.category_code())
            .bind(visibility.is_enabled())
            .bind(visibility.viewer().role_codes().to_vec())
            .bind(keyword_like_pattern(keyword))
            .bind(1_i64)
            .bind(0_i64)
            .fetch_optional(pool)
            .await
            .map_err(map_sqlx)?
            .map(|row| row.try_get::<i64, _>(LIST_TOTAL_SQL_COLUMN))
            .transpose()
            .map_err(map_sqlx)?
            .unwrap_or(0);
    }
    Ok((items, total))
}

pub async fn list_owned_servers(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    owner_user_id: u64,
) -> McpResult<Vec<McpServerRecord>> {
    let query = format!(
        r#"
        SELECT {SERVER_SELECT}
        FROM ai_mcp_server
        WHERE tenant_id = $1 AND organization_id = $2 AND owner_user_id = $3
          AND {ACTIVE_ENTITY_FILTER}
        ORDER BY updated_at DESC, server_key ASC
        "#
    );
    let rows = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(organization_id as i64)
        .bind(owner_user_id as i64)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    rows.iter().map(row_to_server).collect()
}

pub async fn get_server(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    server_key: &str,
) -> McpResult<McpServerRecord> {
    let query = format!(
        r#"
        SELECT {SERVER_SELECT}
        FROM ai_mcp_server
        WHERE tenant_id = $1 AND organization_id = $3 AND server_key = $2 AND deleted_at IS NULL
        LIMIT 1
        "#
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(server_key)
        .bind(organization_id as i64)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    row.as_ref()
        .map(row_to_server)
        .transpose()?
        .ok_or_else(|| McpServiceError::NotFound(server_key.to_string()))
}

/// Catalog-visible server lookup by key, scoped like the catalog list.
///
/// Unlike [`get_server`], a row the caller's visibility scope hides, a draft or
/// a disabled server is reported as `None` instead of leaking it through a
/// guessed key.
pub async fn get_catalog_server(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    user_id: u64,
    server_key: &str,
    visibility: &VisibilityFilter,
) -> McpResult<Option<McpServerRecord>> {
    let query = catalog_server_get_sql();
    let row = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(organization_id as i64)
        .bind(user_id as i64)
        .bind(server_key)
        .bind(visibility.is_enabled())
        .bind(visibility.viewer().role_codes().to_vec())
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    row.as_ref().map(row_to_server).transpose()
}

/// Catalog-visible server by id.
///
/// The read mirrors [`get_catalog_server`] by id, so the parent check of an
/// app-facing sub-resource operation applies the same lifecycle gate and
/// visibility scope as the catalog list. The returned record also supplies the
/// parent server's owning organization for the child query. Admin reads keep
/// using [`get_server_by_id`], which binds the caller's exact scope.
pub async fn get_catalog_server_by_id(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    user_id: u64,
    server_id: u64,
    visibility: &VisibilityFilter,
) -> McpResult<Option<McpServerRecord>> {
    let query = catalog_server_get_by_id_sql();
    let row = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(organization_id as i64)
        .bind(user_id as i64)
        .bind(server_id as i64)
        .bind(visibility.is_enabled())
        .bind(visibility.viewer().role_codes().to_vec())
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    row.as_ref().map(row_to_server).transpose()
}

pub async fn get_server_by_id(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    server_id: u64,
) -> McpResult<McpServerRecord> {
    let query = format!(
        r#"
        SELECT {SERVER_SELECT}
        FROM ai_mcp_server
        WHERE tenant_id = $1 AND organization_id = $3 AND id = $2 AND deleted_at IS NULL
        LIMIT 1
        "#
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(server_id as i64)
        .bind(organization_id as i64)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    row.as_ref()
        .map(row_to_server)
        .transpose()?
        .ok_or_else(|| McpServiceError::NotFound(format!("mcp server {server_id}")))
}

/// The tenant's role-restriction switch for the MCP catalog.
pub async fn get_visibility_policy(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
) -> McpResult<VisibilityPolicyRecord> {
    let row = sqlx::query(
        "SELECT role_restriction_enabled, version, updated_at, updated_by
         FROM ai_mcp_visibility_policy WHERE tenant_id = $1 AND organization_id = $2",
    )
    .bind(tenant_id as i64)
    .bind(organization_id as i64)
    .fetch_optional(pool)
    .await
    .map_err(map_sqlx)?;
    match row {
        Some(row) => Ok(VisibilityPolicyRecord {
            role_restriction_enabled: row.try_get("role_restriction_enabled").map_err(map_sqlx)?,
            version: row.try_get::<i64, _>("version").map_err(map_sqlx)? as u64,
            updated_at: timestamp_to_rfc3339(row.try_get("updated_at").map_err(map_sqlx)?),
            updated_by: row.try_get::<i64, _>("updated_by").map_err(map_sqlx)? as u64,
        }),
        None => Ok(VisibilityPolicyRecord {
            role_restriction_enabled: false,
            version: 1,
            updated_at: String::new(),
            updated_by: 0,
        }),
    }
}

/// Turns role restriction on or off with optimistic concurrency.
pub async fn update_visibility_policy(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    role_restriction_enabled: bool,
    expected_version: u64,
    updated_by: u64,
) -> McpResult<VisibilityPolicyRecord> {
    let mut tx = pool.begin().await.map_err(map_sqlx)?;
    let tenant = tenant_id as i64;
    let organization = organization_id as i64;
    let existing = sqlx::query_scalar::<_, i64>(
        "SELECT version FROM ai_mcp_visibility_policy
         WHERE tenant_id = $1 AND organization_id = $2 FOR UPDATE",
    )
    .bind(tenant)
    .bind(organization)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_sqlx)?;

    match existing {
        None if expected_version > 1 => {
            return Err(McpServiceError::Conflict(
                "visibility policy was created concurrently".to_string(),
            ));
        }
        None => {
            sqlx::query(
                "INSERT INTO ai_mcp_visibility_policy
                     (tenant_id, organization_id, role_restriction_enabled, version, updated_at, updated_by)
                 VALUES ($1, $2, $3, 1, CURRENT_TIMESTAMP, $4)",
            )
            .bind(tenant)
            .bind(organization)
            .bind(role_restriction_enabled)
            .bind(updated_by as i64)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx)?;
        }
        Some(version) if version as u64 != expected_version => {
            return Err(McpServiceError::Conflict(
                "visibility policy version changed".to_string(),
            ));
        }
        Some(_) => {
            sqlx::query(
                "UPDATE ai_mcp_visibility_policy
                 SET role_restriction_enabled = $3,
                     version = version + 1,
                     updated_at = CURRENT_TIMESTAMP,
                     updated_by = $4
                 WHERE tenant_id = $1 AND organization_id = $2",
            )
            .bind(tenant)
            .bind(organization)
            .bind(role_restriction_enabled)
            .bind(updated_by as i64)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx)?;
        }
    }

    let row = sqlx::query(
        "SELECT role_restriction_enabled, version, updated_at, updated_by
         FROM ai_mcp_visibility_policy WHERE tenant_id = $1 AND organization_id = $2",
    )
    .bind(tenant)
    .bind(organization)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    let record = VisibilityPolicyRecord {
        role_restriction_enabled: row.try_get("role_restriction_enabled").map_err(map_sqlx)?,
        version: row.try_get::<i64, _>("version").map_err(map_sqlx)? as u64,
        updated_at: timestamp_to_rfc3339(row.try_get("updated_at").map_err(map_sqlx)?),
        updated_by: row.try_get::<i64, _>("updated_by").map_err(map_sqlx)? as u64,
    };
    tx.commit().await.map_err(map_sqlx)?;
    Ok(record)
}

/// Replaces every role grant of one server and keeps `role_restricted` in the
/// same transaction.
async fn replace_visibility_grants(
    tx: &mut Transaction<'_, Postgres>,
    tenant_id: u64,
    organization_id: u64,
    server_id: u64,
    role_codes: &[String],
) -> McpResult<()> {
    let tenant = tenant_id as i64;
    let organization = organization_id as i64;
    let resource = server_id as i64;
    let grants = normalize_allowed_role_codes(role_codes);
    sqlx::query(
        "DELETE FROM ai_mcp_visibility_grant
         WHERE tenant_id = $1 AND resource_id = $2
           AND EXISTS (SELECT 1 FROM ai_mcp_server
                       WHERE tenant_id = $1 AND organization_id = $3 AND id = $2)",
    )
        .bind(tenant)
        .bind(resource)
        .bind(organization)
        .execute(&mut **tx)
        .await
        .map_err(map_sqlx)?;
    if !grants.is_empty() {
        sqlx::query(
            "INSERT INTO ai_mcp_visibility_grant (tenant_id, resource_id, role_code)
             SELECT $1, $2, UNNEST($3::text[])
             WHERE EXISTS (SELECT 1 FROM ai_mcp_server
                           WHERE tenant_id = $1 AND organization_id = $4 AND id = $2)",
        )
        .bind(tenant)
        .bind(resource)
        .bind(&grants)
        .bind(organization)
        .execute(&mut **tx)
        .await
        .map_err(map_sqlx)?;
    }
    sqlx::query(
        "UPDATE ai_mcp_server SET role_restricted = $3
         WHERE tenant_id = $1 AND organization_id = $4 AND id = $2",
    )
        .bind(tenant)
        .bind(resource)
        .bind(!grants.is_empty())
        .bind(organization)
        .execute(&mut **tx)
        .await
        .map_err(map_sqlx)?;
    Ok(())
}

/// Clones one active public-market MCP server (`organization_id = 0`) into
/// `organization_id` in one transaction, copying connectors, tools, resources,
/// prompts and role grants; the clone is organization-visible and active.
pub async fn import_public_server(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    server_key: &str,
) -> McpResult<McpServerRecord> {
    let mut tx = pool.begin().await.map_err(map_sqlx)?;
    let source = sqlx::query(
        "SELECT id, latest_connector_id, published_connector_id
         FROM ai_mcp_server
         WHERE tenant_id = $1 AND organization_id = 0 AND server_key = $2
           AND deleted_at IS NULL AND lifecycle_status = 1 AND visibility <> 'private'
         LIMIT 1",
    )
    .bind(tenant_id as i64)
    .bind(server_key)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    let Some(source) = source else {
        return Err(McpServiceError::NotFound(server_key.to_string()));
    };
    let source_id: i64 = source.try_get("id").map_err(map_sqlx)?;
    let source_latest: Option<i64> = source.try_get("latest_connector_id").map_err(map_sqlx)?;
    let source_published: Option<i64> =
        source.try_get("published_connector_id").map_err(map_sqlx)?;
    let conflict = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(
             SELECT 1 FROM ai_mcp_server
             WHERE tenant_id = $1 AND organization_id = $2 AND server_key = $3
               AND deleted_at IS NULL
         )",
    )
    .bind(tenant_id as i64)
    .bind(organization_id as i64)
    .bind(server_key)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    if conflict {
        return Err(McpServiceError::Conflict(format!(
            "MCP server already exists in this organization: {server_key}"
        )));
    }
    let new_server_id = resolve_entity_id(0);
    let inserted = sqlx::query(
        "INSERT INTO ai_mcp_server (
             id, uuid, tenant_id, organization_id, owner_user_id, server_key, name, description,
             category_id, category_code, transport, visibility, data_scope,
             health_status, last_checked_at, last_error_masked, lifecycle_status, tags_json,
             role_restricted, icon_ref, cover_ref, screenshot_refs, published_at, deprecated_at,
             version, created_by, updated_by
         )
         SELECT
             $1, $2, tenant_id, $3, $4, server_key, name, description,
             category_id, category_code, transport, 'organization', data_scope,
             health_status, last_checked_at, last_error_masked, 1, tags_json,
             role_restricted, icon_ref, cover_ref, screenshot_refs, published_at, deprecated_at,
             1, $4, $4
         FROM ai_mcp_server
         WHERE id = $5 AND tenant_id = $6 AND organization_id = 0
           AND deleted_at IS NULL AND lifecycle_status = 1 AND visibility <> 'private'",
    )
    .bind(new_server_id)
    .bind(resolve_entity_uuid(""))
    .bind(organization_id as i64)
    .bind(operator_id as i64)
    .bind(source_id)
    .bind(tenant_id as i64)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    if inserted.rows_affected() != 1 {
        return Err(McpServiceError::NotFound(server_key.to_string()));
    }
    let connector_rows = sqlx::query(
        "SELECT id, connector_key, publish_status, transport, endpoint_url, command_ref,
                args_json::text AS args_json, env_schema_json::text AS env_schema_json,
                auth_type, secret_ref, timeout_ms, retry_policy_json::text AS retry_policy_json,
                config_hash, lifecycle_status
         FROM ai_mcp_connector
         WHERE tenant_id = $1 AND organization_id = 0 AND server_id = $2
           AND deleted_at IS NULL",
    )
    .bind(tenant_id as i64)
    .bind(source_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    let mut connector_map: HashMap<i64, i64> = HashMap::new();
    for row in &connector_rows {
        let old_id: i64 = row.try_get("id").map_err(map_sqlx)?;
        let new_connector_id = resolve_entity_id(0);
        sqlx::query(
            "INSERT INTO ai_mcp_connector (
                 id, uuid, tenant_id, organization_id, server_id, connector_key,
                 publish_status, transport, endpoint_url, command_ref, args_json,
                 env_schema_json, auth_type, secret_ref, timeout_ms, retry_policy_json,
                 config_hash, lifecycle_status, version, created_by, updated_by
             ) VALUES (
                 $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11::jsonb, $12::jsonb,
                 $13, $14, $15, $16::jsonb, $17, $18, 1, $19, $19
             )",
        )
        .bind(new_connector_id)
        .bind(resolve_entity_uuid(""))
        .bind(tenant_id as i64)
        .bind(organization_id as i64)
        .bind(new_server_id)
        .bind(row.try_get::<String, _>("connector_key").map_err(map_sqlx)?)
        .bind(row.try_get::<String, _>("publish_status").map_err(map_sqlx)?)
        .bind(row.try_get::<String, _>("transport").map_err(map_sqlx)?)
        .bind(row.try_get::<Option<String>, _>("endpoint_url").map_err(map_sqlx)?)
        .bind(row.try_get::<Option<String>, _>("command_ref").map_err(map_sqlx)?)
        .bind(row.try_get::<String, _>("args_json").map_err(map_sqlx)?)
        .bind(row.try_get::<String, _>("env_schema_json").map_err(map_sqlx)?)
        .bind(row.try_get::<String, _>("auth_type").map_err(map_sqlx)?)
        .bind(row.try_get::<Option<String>, _>("secret_ref").map_err(map_sqlx)?)
        .bind(row.try_get::<i32, _>("timeout_ms").map_err(map_sqlx)?)
        .bind(row.try_get::<String, _>("retry_policy_json").map_err(map_sqlx)?)
        .bind(row.try_get::<Option<String>, _>("config_hash").map_err(map_sqlx)?)
        .bind(row.try_get::<i16, _>("lifecycle_status").map_err(map_sqlx)?)
        .bind(operator_id as i64)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx)?;
        connector_map.insert(old_id, new_connector_id);
    }
    if source_latest.is_some() || source_published.is_some() {
        sqlx::query(
            "UPDATE ai_mcp_server
             SET latest_connector_id = $3, published_connector_id = $4
             WHERE id = $1 AND tenant_id = $2",
        )
        .bind(new_server_id)
        .bind(tenant_id as i64)
        .bind(source_latest.and_then(|id| connector_map.get(&id).copied()))
        .bind(source_published.and_then(|id| connector_map.get(&id).copied()))
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx)?;
    }
    let tool_rows = sqlx::query(
        "SELECT id, connector_id, tool_key, name, description, input_schema_json::text AS input_schema_json,
                output_schema_json::text AS output_schema_json, risk_level, requires_approval,
                enabled, lifecycle_status, rate_limit_policy_json::text AS rate_limit_policy_json,
                schema_hash, discovered_at, sort_weight
         FROM ai_mcp_tool
         WHERE tenant_id = $1 AND organization_id = 0 AND server_id = $2 AND deleted_at IS NULL",
    )
    .bind(tenant_id as i64)
    .bind(source_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    for row in &tool_rows {
        let old_connector: i64 = row.try_get("connector_id").map_err(map_sqlx)?;
        let Some(new_connector) = connector_map.get(&old_connector).copied() else {
            continue;
        };
        sqlx::query(
            "INSERT INTO ai_mcp_tool (
                 id, uuid, tenant_id, organization_id, server_id, connector_id, tool_key,
                 name, description, input_schema_json, output_schema_json, risk_level,
                 requires_approval, enabled, lifecycle_status, rate_limit_policy_json,
                 schema_hash, discovered_at, sort_weight, version, created_by, updated_by
             ) VALUES (
                 $1, $2, $3, $4, $5, $6, $7, $8, $9, $10::jsonb, $11::jsonb, $12,
                 $13, $14, $15, $16::jsonb, $17, $18, $19, 1, $20, $20
             )",
        )
        .bind(resolve_entity_id(0))
        .bind(resolve_entity_uuid(""))
        .bind(tenant_id as i64)
        .bind(organization_id as i64)
        .bind(new_server_id)
        .bind(new_connector)
        .bind(row.try_get::<String, _>("tool_key").map_err(map_sqlx)?)
        .bind(row.try_get::<String, _>("name").map_err(map_sqlx)?)
        .bind(row.try_get::<Option<String>, _>("description").map_err(map_sqlx)?)
        .bind(row.try_get::<String, _>("input_schema_json").map_err(map_sqlx)?)
        .bind(row.try_get::<String, _>("output_schema_json").map_err(map_sqlx)?)
        .bind(row.try_get::<String, _>("risk_level").map_err(map_sqlx)?)
        .bind(row.try_get::<bool, _>("requires_approval").map_err(map_sqlx)?)
        .bind(row.try_get::<bool, _>("enabled").map_err(map_sqlx)?)
        .bind(row.try_get::<i16, _>("lifecycle_status").map_err(map_sqlx)?)
        .bind(row.try_get::<String, _>("rate_limit_policy_json").map_err(map_sqlx)?)
        .bind(row.try_get::<Option<String>, _>("schema_hash").map_err(map_sqlx)?)
        .bind(row.try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("discovered_at").map_err(map_sqlx)?)
        .bind(row.try_get::<i32, _>("sort_weight").map_err(map_sqlx)?)
        .bind(operator_id as i64)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx)?;
    }
    let resource_rows = sqlx::query(
        "SELECT connector_id, resource_key, uri, name, description, mime_type, enabled,
                lifecycle_status, discovered_at
         FROM ai_mcp_resource
         WHERE tenant_id = $1 AND organization_id = 0 AND server_id = $2 AND deleted_at IS NULL",
    )
    .bind(tenant_id as i64)
    .bind(source_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    for row in &resource_rows {
        let old_connector: i64 = row.try_get("connector_id").map_err(map_sqlx)?;
        let Some(new_connector) = connector_map.get(&old_connector).copied() else {
            continue;
        };
        sqlx::query(
            "INSERT INTO ai_mcp_resource (
                 id, uuid, tenant_id, organization_id, server_id, connector_id, resource_key,
                 uri, name, description, mime_type, enabled, lifecycle_status, discovered_at,
                 version, created_by, updated_by
             ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,1,$15,$15)",
        )
        .bind(resolve_entity_id(0))
        .bind(resolve_entity_uuid(""))
        .bind(tenant_id as i64)
        .bind(organization_id as i64)
        .bind(new_server_id)
        .bind(new_connector)
        .bind(row.try_get::<String, _>("resource_key").map_err(map_sqlx)?)
        .bind(row.try_get::<String, _>("uri").map_err(map_sqlx)?)
        .bind(row.try_get::<String, _>("name").map_err(map_sqlx)?)
        .bind(row.try_get::<Option<String>, _>("description").map_err(map_sqlx)?)
        .bind(row.try_get::<Option<String>, _>("mime_type").map_err(map_sqlx)?)
        .bind(row.try_get::<bool, _>("enabled").map_err(map_sqlx)?)
        .bind(row.try_get::<i16, _>("lifecycle_status").map_err(map_sqlx)?)
        .bind(row.try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("discovered_at").map_err(map_sqlx)?)
        .bind(operator_id as i64)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx)?;
    }
    let prompt_rows = sqlx::query(
        "SELECT connector_id, prompt_key, name, description, arguments_schema_json::text AS arguments_schema_json,
                enabled, lifecycle_status, discovered_at
         FROM ai_mcp_prompt
         WHERE tenant_id = $1 AND organization_id = 0 AND server_id = $2 AND deleted_at IS NULL",
    )
    .bind(tenant_id as i64)
    .bind(source_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    for row in &prompt_rows {
        let old_connector: i64 = row.try_get("connector_id").map_err(map_sqlx)?;
        let Some(new_connector) = connector_map.get(&old_connector).copied() else {
            continue;
        };
        sqlx::query(
            "INSERT INTO ai_mcp_prompt (
                 id, uuid, tenant_id, organization_id, server_id, connector_id, prompt_key,
                 name, description, arguments_schema_json, enabled, lifecycle_status,
                 discovered_at, version, created_by, updated_by
             ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10::jsonb,$11,$12,$13,1,$14,$14)",
        )
        .bind(resolve_entity_id(0))
        .bind(resolve_entity_uuid(""))
        .bind(tenant_id as i64)
        .bind(organization_id as i64)
        .bind(new_server_id)
        .bind(new_connector)
        .bind(row.try_get::<String, _>("prompt_key").map_err(map_sqlx)?)
        .bind(row.try_get::<String, _>("name").map_err(map_sqlx)?)
        .bind(row.try_get::<Option<String>, _>("description").map_err(map_sqlx)?)
        .bind(row.try_get::<String, _>("arguments_schema_json").map_err(map_sqlx)?)
        .bind(row.try_get::<bool, _>("enabled").map_err(map_sqlx)?)
        .bind(row.try_get::<i16, _>("lifecycle_status").map_err(map_sqlx)?)
        .bind(row.try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("discovered_at").map_err(map_sqlx)?)
        .bind(operator_id as i64)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx)?;
    }
    sqlx::query(
        "INSERT INTO ai_mcp_visibility_grant (tenant_id, resource_id, role_code)
         SELECT tenant_id, $1, role_code FROM ai_mcp_visibility_grant
         WHERE tenant_id = $2 AND resource_id = $3
         ON CONFLICT (tenant_id, resource_id, role_code) DO NOTHING",
    )
    .bind(new_server_id)
    .bind(tenant_id as i64)
    .bind(source_id)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    tx.commit().await.map_err(map_sqlx)?;
    get_server(pool, tenant_id, organization_id, server_key).await
}

pub async fn publish_public_server(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    server_key: &str,
) -> McpResult<PublicMarketPublicationRecord> {
    let mut tx = pool.begin().await.map_err(map_sqlx)?;
    let source = sqlx::query(
        "SELECT id, latest_connector_id, published_connector_id, lifecycle_status, public_market_public_id
         FROM ai_mcp_server
         WHERE tenant_id = $1 AND organization_id = $2 AND server_key = $3
           AND deleted_at IS NULL
         LIMIT 1",
    )
    .bind(tenant_id as i64)
    .bind(organization_id as i64)
    .bind(server_key)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    let Some(source) = source else {
        return Err(McpServiceError::NotFound(server_key.to_string()));
    };
    let source_id: i64 = source.try_get("id").map_err(map_sqlx)?;
    let source_latest: Option<i64> = source.try_get("latest_connector_id").map_err(map_sqlx)?;
    let source_published: Option<i64> =
        source.try_get("published_connector_id").map_err(map_sqlx)?;
    let source_status: i16 = source.try_get("lifecycle_status").map_err(map_sqlx)?;
    if source_status != 1 {
        return Err(McpServiceError::InvalidArgument(
            "only an active MCP server can be published to the public market".to_string(),
        ));
    }
    let existing_public_id: i64 = source
        .try_get("public_market_public_id")
        .map_err(map_sqlx)?;
    if existing_public_id != 0 {
        return Err(McpServiceError::Conflict(format!(
            "MCP server is already published to the public market: {server_key}"
        )));
    }
    let conflict = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(
             SELECT 1 FROM ai_mcp_server
             WHERE tenant_id = $1 AND organization_id = 0 AND server_key = $2
         )",
    )
    .bind(tenant_id as i64)
    .bind(server_key)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    if conflict {
        return Err(McpServiceError::Conflict(format!(
            "MCP server key already exists in the public market: {server_key}"
        )));
    }
    let new_server_id = resolve_entity_id(0);
    let inserted = sqlx::query(
        "INSERT INTO ai_mcp_server (
             id, uuid, tenant_id, organization_id, owner_user_id, server_key, name, description,
             category_id, category_code, transport, visibility, data_scope,
             health_status, last_checked_at, last_error_masked, lifecycle_status, tags_json,
             role_restricted, icon_ref, cover_ref, screenshot_refs, published_at, deprecated_at,
             version, created_by, updated_by,
             public_market_source_organization_id, public_market_source_server_id
         )
         SELECT
             $1, $2, s.tenant_id, 0, $3, s.server_key, s.name, s.description,
             (SELECT c.id FROM ai_mcp_server_category c
              WHERE c.tenant_id = s.tenant_id AND c.organization_id = 0
                AND c.category_code = s.category_code AND c.deleted_at IS NULL
                AND c.lifecycle_status = 1 LIMIT 1),
             CASE WHEN EXISTS (
                 SELECT 1 FROM ai_mcp_server_category c
                 WHERE c.tenant_id = s.tenant_id AND c.organization_id = 0
                   AND c.category_code = s.category_code AND c.deleted_at IS NULL
                   AND c.lifecycle_status = 1
             ) THEN s.category_code ELSE NULL END,
             s.transport, 'public', s.data_scope,
             s.health_status, s.last_checked_at, s.last_error_masked, 1, s.tags_json,
             s.role_restricted, s.icon_ref, s.cover_ref, s.screenshot_refs, s.published_at, s.deprecated_at,
             1, $3, $3, $4, s.id
         FROM ai_mcp_server s
         WHERE s.id = $5 AND s.tenant_id = $6 AND s.organization_id = $7
           AND s.deleted_at IS NULL AND s.lifecycle_status = 1",
    )
    .bind(new_server_id)
    .bind(resolve_entity_uuid(""))
    .bind(operator_id as i64)
    .bind(organization_id as i64)
    .bind(source_id)
    .bind(tenant_id as i64)
    .bind(organization_id as i64)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    if inserted.rows_affected() != 1 {
        return Err(McpServiceError::NotFound(server_key.to_string()));
    }
    let connector_rows = sqlx::query(
        "SELECT id, connector_key, publish_status, transport, endpoint_url, command_ref,
                args_json::text AS args_json, env_schema_json::text AS env_schema_json,
                auth_type, secret_ref, timeout_ms, retry_policy_json::text AS retry_policy_json,
                config_hash, lifecycle_status
         FROM ai_mcp_connector
         WHERE tenant_id = $1 AND organization_id = $2 AND server_id = $3
           AND deleted_at IS NULL",
    )
    .bind(tenant_id as i64)
    .bind(organization_id as i64)
    .bind(source_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    let mut connector_map: HashMap<i64, i64> = HashMap::new();
    for row in &connector_rows {
        let old_id: i64 = row.try_get("id").map_err(map_sqlx)?;
        let new_connector_id = resolve_entity_id(0);
        sqlx::query(
            "INSERT INTO ai_mcp_connector (
                 id, uuid, tenant_id, organization_id, server_id, connector_key,
                 publish_status, transport, endpoint_url, command_ref, args_json,
                 env_schema_json, auth_type, secret_ref, timeout_ms, retry_policy_json,
                 config_hash, lifecycle_status, version, created_by, updated_by
             ) VALUES (
                 $1, $2, $3, 0, $4, $5, $6, $7, $8, $9, $10::jsonb, $11::jsonb,
                 $12, $13, $14, $15::jsonb, $16, $17, 1, $18, $18
             )",
        )
        .bind(new_connector_id)
        .bind(resolve_entity_uuid(""))
        .bind(tenant_id as i64)
        .bind(new_server_id)
        .bind(row.try_get::<String, _>("connector_key").map_err(map_sqlx)?)
        .bind(row.try_get::<String, _>("publish_status").map_err(map_sqlx)?)
        .bind(row.try_get::<String, _>("transport").map_err(map_sqlx)?)
        .bind(row.try_get::<Option<String>, _>("endpoint_url").map_err(map_sqlx)?)
        .bind(row.try_get::<Option<String>, _>("command_ref").map_err(map_sqlx)?)
        .bind(row.try_get::<String, _>("args_json").map_err(map_sqlx)?)
        .bind(row.try_get::<String, _>("env_schema_json").map_err(map_sqlx)?)
        .bind(row.try_get::<String, _>("auth_type").map_err(map_sqlx)?)
        .bind(row.try_get::<Option<String>, _>("secret_ref").map_err(map_sqlx)?)
        .bind(row.try_get::<i32, _>("timeout_ms").map_err(map_sqlx)?)
        .bind(row.try_get::<String, _>("retry_policy_json").map_err(map_sqlx)?)
        .bind(row.try_get::<Option<String>, _>("config_hash").map_err(map_sqlx)?)
        .bind(row.try_get::<i16, _>("lifecycle_status").map_err(map_sqlx)?)
        .bind(operator_id as i64)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx)?;
        connector_map.insert(old_id, new_connector_id);
    }
    if source_latest.is_some() || source_published.is_some() {
        sqlx::query(
            "UPDATE ai_mcp_server
             SET latest_connector_id = $3, published_connector_id = $4
             WHERE id = $1 AND tenant_id = $2 AND organization_id = 0",
        )
        .bind(new_server_id)
        .bind(tenant_id as i64)
        .bind(source_latest.and_then(|id| connector_map.get(&id).copied()))
        .bind(source_published.and_then(|id| connector_map.get(&id).copied()))
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx)?;
    }
    let tool_rows = sqlx::query(
        "SELECT id, connector_id, tool_key, name, description, input_schema_json::text AS input_schema_json,
                output_schema_json::text AS output_schema_json, risk_level, requires_approval,
                enabled, lifecycle_status, rate_limit_policy_json::text AS rate_limit_policy_json,
                schema_hash, discovered_at, sort_weight
         FROM ai_mcp_tool
         WHERE tenant_id = $1 AND organization_id = $2 AND server_id = $3 AND deleted_at IS NULL",
    )
    .bind(tenant_id as i64)
    .bind(organization_id as i64)
    .bind(source_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    for row in &tool_rows {
        let old_connector: i64 = row.try_get("connector_id").map_err(map_sqlx)?;
        let Some(new_connector) = connector_map.get(&old_connector).copied() else {
            continue;
        };
        sqlx::query(
            "INSERT INTO ai_mcp_tool (
                 id, uuid, tenant_id, organization_id, server_id, connector_id, tool_key,
                 name, description, input_schema_json, output_schema_json, risk_level,
                 requires_approval, enabled, lifecycle_status, rate_limit_policy_json,
                 schema_hash, discovered_at, sort_weight, version, created_by, updated_by
             ) VALUES (
                 $1, $2, $3, 0, $4, $5, $6, $7, $8, $9::jsonb, $10::jsonb, $11,
                 $12, $13, $14, $15::jsonb, $16, $17, $18, 1, $19, $19
             )",
        )
        .bind(resolve_entity_id(0))
        .bind(resolve_entity_uuid(""))
        .bind(tenant_id as i64)
        .bind(new_server_id)
        .bind(new_connector)
        .bind(row.try_get::<String, _>("tool_key").map_err(map_sqlx)?)
        .bind(row.try_get::<String, _>("name").map_err(map_sqlx)?)
        .bind(row.try_get::<Option<String>, _>("description").map_err(map_sqlx)?)
        .bind(row.try_get::<String, _>("input_schema_json").map_err(map_sqlx)?)
        .bind(row.try_get::<String, _>("output_schema_json").map_err(map_sqlx)?)
        .bind(row.try_get::<String, _>("risk_level").map_err(map_sqlx)?)
        .bind(row.try_get::<bool, _>("requires_approval").map_err(map_sqlx)?)
        .bind(row.try_get::<bool, _>("enabled").map_err(map_sqlx)?)
        .bind(row.try_get::<i16, _>("lifecycle_status").map_err(map_sqlx)?)
        .bind(row.try_get::<String, _>("rate_limit_policy_json").map_err(map_sqlx)?)
        .bind(row.try_get::<Option<String>, _>("schema_hash").map_err(map_sqlx)?)
        .bind(row.try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("discovered_at").map_err(map_sqlx)?)
        .bind(row.try_get::<i32, _>("sort_weight").map_err(map_sqlx)?)
        .bind(operator_id as i64)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx)?;
    }
    let resource_rows = sqlx::query(
        "SELECT connector_id, resource_key, uri, name, description, mime_type, enabled,
                lifecycle_status, discovered_at
         FROM ai_mcp_resource
         WHERE tenant_id = $1 AND organization_id = $2 AND server_id = $3 AND deleted_at IS NULL",
    )
    .bind(tenant_id as i64)
    .bind(organization_id as i64)
    .bind(source_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    for row in &resource_rows {
        let old_connector: i64 = row.try_get("connector_id").map_err(map_sqlx)?;
        let Some(new_connector) = connector_map.get(&old_connector).copied() else {
            continue;
        };
        sqlx::query(
            "INSERT INTO ai_mcp_resource (
                 id, uuid, tenant_id, organization_id, server_id, connector_id, resource_key,
                 uri, name, description, mime_type, enabled, lifecycle_status, discovered_at,
                 version, created_by, updated_by
             ) VALUES ($1,$2,$3,0,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,1,$14,$14)",
        )
        .bind(resolve_entity_id(0))
        .bind(resolve_entity_uuid(""))
        .bind(tenant_id as i64)
        .bind(new_server_id)
        .bind(new_connector)
        .bind(row.try_get::<String, _>("resource_key").map_err(map_sqlx)?)
        .bind(row.try_get::<String, _>("uri").map_err(map_sqlx)?)
        .bind(row.try_get::<String, _>("name").map_err(map_sqlx)?)
        .bind(row.try_get::<Option<String>, _>("description").map_err(map_sqlx)?)
        .bind(row.try_get::<Option<String>, _>("mime_type").map_err(map_sqlx)?)
        .bind(row.try_get::<bool, _>("enabled").map_err(map_sqlx)?)
        .bind(row.try_get::<i16, _>("lifecycle_status").map_err(map_sqlx)?)
        .bind(row.try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("discovered_at").map_err(map_sqlx)?)
        .bind(operator_id as i64)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx)?;
    }
    let prompt_rows = sqlx::query(
        "SELECT connector_id, prompt_key, name, description, arguments_schema_json::text AS arguments_schema_json,
                enabled, lifecycle_status, discovered_at
         FROM ai_mcp_prompt
         WHERE tenant_id = $1 AND organization_id = $2 AND server_id = $3 AND deleted_at IS NULL",
    )
    .bind(tenant_id as i64)
    .bind(organization_id as i64)
    .bind(source_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    for row in &prompt_rows {
        let old_connector: i64 = row.try_get("connector_id").map_err(map_sqlx)?;
        let Some(new_connector) = connector_map.get(&old_connector).copied() else {
            continue;
        };
        sqlx::query(
            "INSERT INTO ai_mcp_prompt (
                 id, uuid, tenant_id, organization_id, server_id, connector_id, prompt_key,
                 name, description, arguments_schema_json, enabled, lifecycle_status,
                 discovered_at, version, created_by, updated_by
             ) VALUES ($1,$2,$3,0,$4,$5,$6,$7,$8,$9::jsonb,$10,$11,$12,1,$13,$13)",
        )
        .bind(resolve_entity_id(0))
        .bind(resolve_entity_uuid(""))
        .bind(tenant_id as i64)
        .bind(new_server_id)
        .bind(new_connector)
        .bind(row.try_get::<String, _>("prompt_key").map_err(map_sqlx)?)
        .bind(row.try_get::<String, _>("name").map_err(map_sqlx)?)
        .bind(row.try_get::<Option<String>, _>("description").map_err(map_sqlx)?)
        .bind(row.try_get::<String, _>("arguments_schema_json").map_err(map_sqlx)?)
        .bind(row.try_get::<bool, _>("enabled").map_err(map_sqlx)?)
        .bind(row.try_get::<i16, _>("lifecycle_status").map_err(map_sqlx)?)
        .bind(row.try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("discovered_at").map_err(map_sqlx)?)
        .bind(operator_id as i64)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx)?;
    }
    sqlx::query(
        "INSERT INTO ai_mcp_visibility_grant (tenant_id, resource_id, role_code)
         SELECT tenant_id, $1, role_code FROM ai_mcp_visibility_grant
         WHERE tenant_id = $2 AND resource_id = $3
         ON CONFLICT (tenant_id, resource_id, role_code) DO NOTHING",
    )
    .bind(new_server_id)
    .bind(tenant_id as i64)
    .bind(source_id)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    let linked = sqlx::query(
        "UPDATE ai_mcp_server
         SET public_market_public_id = $4, version = version + 1,
             updated_at = CURRENT_TIMESTAMP
         WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
           AND deleted_at IS NULL AND public_market_public_id = 0",
    )
    .bind(source_id)
    .bind(tenant_id as i64)
    .bind(organization_id as i64)
    .bind(new_server_id)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    if linked.rows_affected() != 1 {
        return Err(McpServiceError::Conflict(format!(
            "MCP server changed while publishing: {server_key}"
        )));
    }
    tx.commit().await.map_err(map_sqlx)?;
    Ok(PublicMarketPublicationRecord {
        source_id: source_id as u64,
        source_key: server_key.to_string(),
        public_id: new_server_id as u64,
    })
}

pub async fn unpublish_public_server(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    server_key: &str,
) -> McpResult<()> {
    let mut tx = pool.begin().await.map_err(map_sqlx)?;
    let source = sqlx::query(
        "SELECT id, public_market_public_id
         FROM ai_mcp_server
         WHERE tenant_id = $1 AND organization_id = $2 AND server_key = $3
           AND deleted_at IS NULL
         LIMIT 1",
    )
    .bind(tenant_id as i64)
    .bind(organization_id as i64)
    .bind(server_key)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    let Some(source) = source else {
        return Err(McpServiceError::NotFound(server_key.to_string()));
    };
    let source_id: i64 = source.try_get("id").map_err(map_sqlx)?;
    let public_id: i64 = source.try_get("public_market_public_id").map_err(map_sqlx)?;
    if public_id == 0 {
        return Err(McpServiceError::NotFound(format!(
            "MCP server is not published to the public market: {server_key}"
        )));
    }
    for sql in [
        "DELETE FROM ai_mcp_visibility_grant WHERE tenant_id = $1 AND resource_id = $2",
        "DELETE FROM ai_mcp_prompt WHERE tenant_id = $1 AND organization_id = 0 AND server_id = $2",
        "DELETE FROM ai_mcp_resource WHERE tenant_id = $1 AND organization_id = 0 AND server_id = $2",
        "DELETE FROM ai_mcp_tool WHERE tenant_id = $1 AND organization_id = 0 AND server_id = $2",
        "DELETE FROM ai_mcp_connector WHERE tenant_id = $1 AND organization_id = 0 AND server_id = $2",
    ] {
        sqlx::query(sql)
            .bind(tenant_id as i64)
            .bind(public_id)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx)?;
    }
    let deleted = sqlx::query(
        "DELETE FROM ai_mcp_server
         WHERE id = $1 AND tenant_id = $2 AND organization_id = 0
           AND public_market_source_organization_id = $3
           AND public_market_source_server_id = $4",
    )
    .bind(public_id)
    .bind(tenant_id as i64)
    .bind(organization_id as i64)
    .bind(source_id)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    if deleted.rows_affected() != 1 {
        return Err(McpServiceError::NotFound(format!(
            "MCP server is not published to the public market: {server_key}"
        )));
    }
    sqlx::query(
        "UPDATE ai_mcp_server
         SET public_market_public_id = 0, version = version + 1,
             updated_at = CURRENT_TIMESTAMP
         WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
           AND deleted_at IS NULL",
    )
    .bind(source_id)
    .bind(tenant_id as i64)
    .bind(organization_id as i64)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    tx.commit().await.map_err(map_sqlx)
}

pub async fn list_public_server_publications(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
) -> McpResult<Vec<PublicMarketPublicationRecord>> {
    let rows = sqlx::query(
        "SELECT id, server_key, public_market_public_id
         FROM ai_mcp_server
         WHERE tenant_id = $1 AND organization_id = $2
           AND deleted_at IS NULL AND public_market_public_id <> 0
         ORDER BY id ASC",
    )
    .bind(tenant_id as i64)
    .bind(organization_id as i64)
    .fetch_all(pool)
    .await
    .map_err(map_sqlx)?;
    rows.iter()
        .map(|row| {
            Ok(PublicMarketPublicationRecord {
                source_id: row.try_get::<i64, _>("id").map_err(map_sqlx)? as u64,
                source_key: row.try_get("server_key").map_err(map_sqlx)?,
                public_id: row
                    .try_get::<i64, _>("public_market_public_id")
                    .map_err(map_sqlx)? as u64,
            })
        })
        .collect()
}

pub async fn upsert_server(pool: &PgPool, record: McpServerRecord) -> McpResult<McpServerRecord> {
    let id = resolve_entity_id(record.id);
    let uuid = resolve_entity_uuid(&record.uuid);
    let tags_json = bind_json_string(&string_list_to_json(&record.tags, "tags")?, "tags_json")?;
    let screenshot_refs_json = bind_json_string(
        &string_list_to_json(&record.screenshot_refs, "screenshot_refs")?,
        "screenshot_refs",
    )?;
    let mut tx = pool.begin().await.map_err(map_sqlx)?;
    let query = format!(
        r#"
        INSERT INTO ai_mcp_server (
            id, uuid, tenant_id, organization_id, owner_user_id, server_key, name, description,
            category_id, category_code, transport, visibility, data_scope, latest_connector_id,
            published_connector_id, health_status, lifecycle_status, tags_json,
            role_restricted, icon_ref, cover_ref, screenshot_refs, version, created_by, updated_by
        ) VALUES (
            $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18,
            $19, $20, $21, $22, $23, $24, $25
        )
        ON CONFLICT (tenant_id, organization_id, server_key) DO UPDATE SET
            organization_id = EXCLUDED.organization_id,
            owner_user_id = EXCLUDED.owner_user_id,
            name = EXCLUDED.name,
            description = EXCLUDED.description,
            category_id = EXCLUDED.category_id,
            category_code = EXCLUDED.category_code,
            transport = EXCLUDED.transport,
            visibility = EXCLUDED.visibility,
            data_scope = EXCLUDED.data_scope,
            latest_connector_id = EXCLUDED.latest_connector_id,
            published_connector_id = EXCLUDED.published_connector_id,
            health_status = EXCLUDED.health_status,
            lifecycle_status = EXCLUDED.lifecycle_status,
            tags_json = EXCLUDED.tags_json,
            role_restricted = EXCLUDED.role_restricted,
            icon_ref = EXCLUDED.icon_ref,
            cover_ref = EXCLUDED.cover_ref,
            screenshot_refs = EXCLUDED.screenshot_refs,
            version = ai_mcp_server.version + 1,
            updated_by = EXCLUDED.updated_by,
            updated_at = CURRENT_TIMESTAMP,
            deleted_at = NULL
        RETURNING id
        "#
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(id)
        .bind(uuid)
        .bind(record.tenant_id as i64)
        .bind(record.organization_id as i64)
        .bind(record.owner_user_id as i64)
        .bind(&record.server_key)
        .bind(&record.name)
        .bind(&record.description)
        .bind(record.category_id.map(|value| value as i64))
        .bind(&record.category_code)
        .bind(record.transport.as_str())
        .bind(record.visibility.as_str())
        .bind(record.data_scope.as_db_code())
        .bind(record.latest_connector_id.map(|value| value as i64))
        .bind(record.published_connector_id.map(|value| value as i64))
        .bind(record.health_status.as_str())
        .bind(record.lifecycle_status.as_db_code())
        .bind(tags_json)
        .bind(!record.allowed_role_codes.is_empty())
        .bind(&record.icon_ref)
        .bind(&record.cover_ref)
        .bind(screenshot_refs_json)
        .bind(record.version as i64)
        .bind(record.created_by as i64)
        .bind(record.updated_by as i64)
        .fetch_one(&mut *tx)
        .await
        .map_err(map_sqlx)?;
    let server_id = row.try_get::<i64, _>("id").map_err(map_sqlx)? as u64;
    replace_visibility_grants(
        &mut tx,
        record.tenant_id,
        record.organization_id,
        server_id,
        &record.allowed_role_codes,
    )
    .await?;
    tx.commit().await.map_err(map_sqlx)?;
    get_server(
        pool,
        record.tenant_id,
        record.organization_id,
        &record.server_key,
    )
    .await
}

pub async fn delete_server(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    server_key: &str,
) -> McpResult<McpServerRecord> {
    let query = format!(
        r#"
        UPDATE ai_mcp_server
        SET lifecycle_status = 4, deleted_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP
        WHERE tenant_id = $1 AND organization_id = $3 AND server_key = $2 AND deleted_at IS NULL
        RETURNING {SERVER_SELECT}
        "#
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(server_key)
        .bind(organization_id as i64)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    row.as_ref()
        .map(row_to_server)
        .transpose()?
        .ok_or_else(|| McpServiceError::NotFound(server_key.to_string()))
}

pub async fn list_connectors(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    server_id: u64,
) -> McpResult<Vec<McpConnectorRecord>> {
    let query = format!(
        r#"
        SELECT {CONNECTOR_SELECT}
        FROM ai_mcp_connector
        WHERE tenant_id = $1 AND server_id = $2 AND organization_id = $3
          AND {ACTIVE_ENTITY_FILTER}
        ORDER BY created_at DESC, id DESC
        "#
    );
    let rows = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(server_id as i64)
        .bind(organization_id as i64)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    rows.iter().map(row_to_connector).collect()
}

/// Admin connector page: the store applies the keyword and the page window and
/// returns the filtered total with the rows.
pub async fn list_connectors_page(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    server_id: u64,
    keyword: Option<&str>,
    limit: i64,
    offset: i64,
) -> McpResult<(Vec<McpConnectorRecord>, i64)> {
    let rows = sqlx::query(CONNECTOR_PAGE_SQL)
        .bind(tenant_id as i64)
        .bind(server_id as i64)
        .bind(organization_id as i64)
        .bind(keyword_like_pattern(keyword))
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    let (items, mut total) = map_page(rows, row_to_connector)?;
    if items.is_empty() && offset > 0 {
        total = sqlx::query(CONNECTOR_PAGE_SQL)
            .bind(tenant_id as i64)
            .bind(server_id as i64)
            .bind(organization_id as i64)
            .bind(keyword_like_pattern(keyword))
            .bind(1_i64)
            .bind(0_i64)
            .fetch_optional(pool)
            .await
            .map_err(map_sqlx)?
            .map(|row| row.try_get::<i64, _>(LIST_TOTAL_SQL_COLUMN))
            .transpose()
            .map_err(map_sqlx)?
            .unwrap_or(0);
    }
    Ok((items, total))
}

pub async fn get_connector(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    server_id: u64,
    connector_key: &str,
) -> McpResult<McpConnectorRecord> {
    let query = format!(
        r#"
        SELECT {CONNECTOR_SELECT}
        FROM ai_mcp_connector
        WHERE tenant_id = $1 AND server_id = $2 AND connector_key = $3
          AND organization_id = $4 AND deleted_at IS NULL
        LIMIT 1
        "#
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(server_id as i64)
        .bind(connector_key)
        .bind(organization_id as i64)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    row.as_ref()
        .map(row_to_connector)
        .transpose()?
        .ok_or_else(|| McpServiceError::NotFound(connector_key.to_string()))
}

pub async fn upsert_connector(
    pool: &PgPool,
    record: McpConnectorRecord,
) -> McpResult<McpConnectorRecord> {
    let id = resolve_entity_id(record.id);
    let uuid = resolve_entity_uuid(&record.uuid);
    let args_json = bind_json_string(&record.args_json, "args_json")?;
    let env_schema_json = bind_json_string(&record.env_schema_json, "env_schema_json")?;
    let retry_policy_json = bind_json_string(&record.retry_policy_json, "retry_policy_json")?;
    let query = format!(
        r#"
        INSERT INTO ai_mcp_connector (
            id, uuid, tenant_id, organization_id, server_id, connector_key, publish_status,
            transport, endpoint_url, command_ref, args_json, env_schema_json, auth_type,
            secret_ref, timeout_ms, retry_policy_json, config_hash, lifecycle_status, version,
            created_by, updated_by
        ) SELECT
            $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18,
            $19, $20, $21
        WHERE EXISTS (
            SELECT 1 FROM ai_mcp_server
            WHERE tenant_id = $3 AND organization_id = $4 AND id = $5 AND deleted_at IS NULL
        )
        ON CONFLICT (tenant_id, server_id, connector_key) DO UPDATE SET
            publish_status = EXCLUDED.publish_status,
            transport = EXCLUDED.transport,
            endpoint_url = EXCLUDED.endpoint_url,
            command_ref = EXCLUDED.command_ref,
            args_json = EXCLUDED.args_json,
            env_schema_json = EXCLUDED.env_schema_json,
            auth_type = EXCLUDED.auth_type,
            secret_ref = EXCLUDED.secret_ref,
            timeout_ms = EXCLUDED.timeout_ms,
            retry_policy_json = EXCLUDED.retry_policy_json,
            config_hash = EXCLUDED.config_hash,
            lifecycle_status = EXCLUDED.lifecycle_status,
            version = ai_mcp_connector.version + 1,
            updated_by = EXCLUDED.updated_by,
            updated_at = CURRENT_TIMESTAMP,
            deleted_at = NULL
        WHERE ai_mcp_connector.organization_id = EXCLUDED.organization_id
        RETURNING {CONNECTOR_SELECT}
        "#
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(id)
        .bind(uuid)
        .bind(record.tenant_id as i64)
        .bind(record.organization_id as i64)
        .bind(record.server_id as i64)
        .bind(&record.connector_key)
        .bind(record.publish_status.as_str())
        .bind(record.transport.as_str())
        .bind(&record.endpoint_url)
        .bind(&record.command_ref)
        .bind(args_json)
        .bind(env_schema_json)
        .bind(record.auth_type.as_str())
        .bind(&record.secret_ref)
        .bind(record.timeout_ms as i32)
        .bind(retry_policy_json)
        .bind(&record.config_hash)
        .bind(record.lifecycle_status.as_db_code())
        .bind(record.version as i64)
        .bind(record.created_by as i64)
        .bind(record.updated_by as i64)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    row.as_ref()
        .map(row_to_connector)
        .transpose()?
        .ok_or_else(|| McpServiceError::NotFound(record.connector_key.clone()))
}

pub async fn delete_connector(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    server_id: u64,
    connector_key: &str,
) -> McpResult<McpConnectorRecord> {
    let query = format!(
        r#"
        UPDATE ai_mcp_connector
        SET lifecycle_status = 4, deleted_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP
        WHERE tenant_id = $1 AND server_id = $2 AND connector_key = $3
          AND organization_id = $4 AND deleted_at IS NULL
        RETURNING {CONNECTOR_SELECT}
        "#
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(server_id as i64)
        .bind(connector_key)
        .bind(organization_id as i64)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    row.as_ref()
        .map(row_to_connector)
        .transpose()?
        .ok_or_else(|| McpServiceError::NotFound(connector_key.to_string()))
}

/// App-facing tool read: only rows the server currently serves.
///
/// The backend-admin listing does not use this predicate (see [`list_tools`]),
/// because an operator has to see the disabled rows too.
const ENABLED_TOOL_FILTER: &str = "enabled = TRUE AND lifecycle_status = 1";

/// Tool list statement of one server.
///
/// `include_disabled = false` keeps the app predicate so the marketplace never
/// offers a tool the server does not serve; `true` drops the `enabled` gate for
/// the backend-admin listing while still hiding soft-deleted rows, matching the
/// per-key `get_tool` read the admin surface already uses.
fn tool_list_sql(include_disabled: bool) -> String {
    let enabled_gate = if include_disabled {
        String::new()
    } else {
        format!(" AND {ENABLED_TOOL_FILTER}")
    };
    format!(
        r#"
        SELECT {TOOL_SELECT}
        FROM ai_mcp_tool
        WHERE tenant_id = $1 AND server_id = $2 AND organization_id = $3
          AND deleted_at IS NULL{enabled_gate}
        ORDER BY sort_weight ASC, created_at DESC, id DESC
        "#
    )
}

pub async fn list_tools(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    server_id: u64,
    include_disabled: bool,
) -> McpResult<Vec<McpToolRecord>> {
    let query = tool_list_sql(include_disabled);
    let rows = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(server_id as i64)
        .bind(organization_id as i64)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    rows.iter().map(row_to_tool).collect()
}

pub async fn get_tool(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    server_id: u64,
    tool_key: &str,
) -> McpResult<McpToolRecord> {
    let query = format!(
        r#"
        SELECT {TOOL_SELECT}
        FROM ai_mcp_tool
        WHERE tenant_id = $1 AND server_id = $2 AND tool_key = $3
          AND organization_id = $4 AND deleted_at IS NULL
        LIMIT 1
        "#
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(server_id as i64)
        .bind(tool_key)
        .bind(organization_id as i64)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    row.as_ref()
        .map(row_to_tool)
        .transpose()?
        .ok_or_else(|| McpServiceError::NotFound(tool_key.to_string()))
}

pub async fn upsert_tool(pool: &PgPool, record: McpToolRecord) -> McpResult<McpToolRecord> {
    let id = resolve_entity_id(record.id);
    let uuid = resolve_entity_uuid(&record.uuid);
    let input_schema_json = bind_json_string(&record.input_schema_json, "input_schema_json")?;
    let output_schema_json = bind_json_string(&record.output_schema_json, "output_schema_json")?;
    let rate_limit_policy_json =
        bind_json_string(&record.rate_limit_policy_json, "rate_limit_policy_json")?;
    let query = format!(
        r#"
        INSERT INTO ai_mcp_tool (
            id, uuid, tenant_id, organization_id, server_id, connector_id, tool_key, name,
            description, input_schema_json, output_schema_json, risk_level, requires_approval,
            enabled, lifecycle_status, rate_limit_policy_json, schema_hash, sort_weight, version,
            created_by, updated_by
        ) SELECT
            $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18,
            $19, $20, $21
        WHERE EXISTS (
            SELECT 1 FROM ai_mcp_server
            WHERE tenant_id = $3 AND organization_id = $4 AND id = $5 AND deleted_at IS NULL
        ) AND EXISTS (
            SELECT 1 FROM ai_mcp_connector
            WHERE tenant_id = $3 AND organization_id = $4 AND server_id = $5 AND id = $6
              AND deleted_at IS NULL
        )
        ON CONFLICT (tenant_id, server_id, tool_key) DO UPDATE SET
            connector_id = EXCLUDED.connector_id,
            name = EXCLUDED.name,
            description = EXCLUDED.description,
            input_schema_json = EXCLUDED.input_schema_json,
            output_schema_json = EXCLUDED.output_schema_json,
            risk_level = EXCLUDED.risk_level,
            requires_approval = EXCLUDED.requires_approval,
            enabled = EXCLUDED.enabled,
            lifecycle_status = EXCLUDED.lifecycle_status,
            rate_limit_policy_json = EXCLUDED.rate_limit_policy_json,
            schema_hash = EXCLUDED.schema_hash,
            sort_weight = EXCLUDED.sort_weight,
            version = ai_mcp_tool.version + 1,
            updated_by = EXCLUDED.updated_by,
            updated_at = CURRENT_TIMESTAMP,
            deleted_at = NULL
        WHERE ai_mcp_tool.organization_id = EXCLUDED.organization_id
        RETURNING {TOOL_SELECT}
        "#
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(id)
        .bind(uuid)
        .bind(record.tenant_id as i64)
        .bind(record.organization_id as i64)
        .bind(record.server_id as i64)
        .bind(record.connector_id as i64)
        .bind(&record.tool_key)
        .bind(&record.name)
        .bind(&record.description)
        .bind(input_schema_json)
        .bind(output_schema_json)
        .bind(&record.risk_level)
        .bind(record.requires_approval)
        .bind(record.enabled)
        .bind(record.lifecycle_status.as_db_code())
        .bind(rate_limit_policy_json)
        .bind(&record.schema_hash)
        .bind(record.sort_weight)
        .bind(record.version as i64)
        .bind(record.created_by as i64)
        .bind(record.updated_by as i64)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    row.as_ref()
        .map(row_to_tool)
        .transpose()?
        .ok_or_else(|| McpServiceError::NotFound(record.tool_key.clone()))
}

pub async fn delete_tool(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    server_id: u64,
    tool_key: &str,
) -> McpResult<McpToolRecord> {
    let query = format!(
        r#"
        UPDATE ai_mcp_tool
        SET lifecycle_status = 4, deleted_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP
        WHERE tenant_id = $1 AND server_id = $2 AND tool_key = $3
          AND organization_id = $4 AND deleted_at IS NULL
        RETURNING {TOOL_SELECT}
        "#
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(server_id as i64)
        .bind(tool_key)
        .bind(organization_id as i64)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    row.as_ref()
        .map(row_to_tool)
        .transpose()?
        .ok_or_else(|| McpServiceError::NotFound(tool_key.to_string()))
}

/// App-facing resource read: only rows the server currently serves.
///
/// The backend-admin listing does not use this predicate (see
/// [`list_resources`]), because an operator has to see the disabled rows too.
const ENABLED_RESOURCE_FILTER: &str = "enabled = TRUE AND lifecycle_status = 1";

/// Resource list statement of one server.
///
/// `include_disabled = false` keeps the app predicate so the marketplace never
/// offers a resource the server does not serve; `true` drops the `enabled` gate
/// for the backend-admin listing while still hiding soft-deleted rows, matching
/// the per-key `get_resource` read the admin surface already uses.
fn resource_list_sql(include_disabled: bool) -> String {
    let enabled_gate = if include_disabled {
        String::new()
    } else {
        format!(" AND {ENABLED_RESOURCE_FILTER}")
    };
    format!(
        r#"
        SELECT {RESOURCE_SELECT}
        FROM ai_mcp_resource
        WHERE tenant_id = $1 AND server_id = $2 AND organization_id = $3
          AND deleted_at IS NULL{enabled_gate}
        ORDER BY created_at DESC, id DESC
        "#
    )
}

pub async fn list_resources(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    server_id: u64,
    include_disabled: bool,
) -> McpResult<Vec<McpResourceRecord>> {
    let query = resource_list_sql(include_disabled);
    let rows = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(server_id as i64)
        .bind(organization_id as i64)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    rows.iter().map(row_to_resource).collect()
}

pub async fn get_resource(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    server_id: u64,
    resource_key: &str,
) -> McpResult<McpResourceRecord> {
    let query = format!(
        r#"
        SELECT {RESOURCE_SELECT}
        FROM ai_mcp_resource
        WHERE tenant_id = $1 AND server_id = $2 AND resource_key = $3
          AND organization_id = $4 AND deleted_at IS NULL
        LIMIT 1
        "#
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(server_id as i64)
        .bind(resource_key)
        .bind(organization_id as i64)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    row.as_ref()
        .map(row_to_resource)
        .transpose()?
        .ok_or_else(|| McpServiceError::NotFound(resource_key.to_string()))
}

pub async fn upsert_resource(
    pool: &PgPool,
    record: McpResourceRecord,
) -> McpResult<McpResourceRecord> {
    let id = resolve_entity_id(record.id);
    let uuid = resolve_entity_uuid(&record.uuid);
    let query = format!(
        r#"
        INSERT INTO ai_mcp_resource (
            id, uuid, tenant_id, organization_id, server_id, connector_id, resource_key, uri,
            name, description, mime_type, enabled, lifecycle_status, version, created_by,
            updated_by
        ) SELECT $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16
        WHERE EXISTS (
            SELECT 1 FROM ai_mcp_server
            WHERE tenant_id = $3 AND organization_id = $4 AND id = $5 AND deleted_at IS NULL
        ) AND EXISTS (
            SELECT 1 FROM ai_mcp_connector
            WHERE tenant_id = $3 AND organization_id = $4 AND server_id = $5 AND id = $6
              AND deleted_at IS NULL
        )
        ON CONFLICT (tenant_id, server_id, resource_key) DO UPDATE SET
            connector_id = EXCLUDED.connector_id,
            uri = EXCLUDED.uri,
            name = EXCLUDED.name,
            description = EXCLUDED.description,
            mime_type = EXCLUDED.mime_type,
            enabled = EXCLUDED.enabled,
            lifecycle_status = EXCLUDED.lifecycle_status,
            version = ai_mcp_resource.version + 1,
            updated_by = EXCLUDED.updated_by,
            updated_at = CURRENT_TIMESTAMP,
            deleted_at = NULL
        WHERE ai_mcp_resource.organization_id = EXCLUDED.organization_id
        RETURNING {RESOURCE_SELECT}
        "#
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(id)
        .bind(uuid)
        .bind(record.tenant_id as i64)
        .bind(record.organization_id as i64)
        .bind(record.server_id as i64)
        .bind(record.connector_id as i64)
        .bind(&record.resource_key)
        .bind(&record.uri)
        .bind(&record.name)
        .bind(&record.description)
        .bind(&record.mime_type)
        .bind(record.enabled)
        .bind(record.lifecycle_status.as_db_code())
        .bind(record.version as i64)
        .bind(record.created_by as i64)
        .bind(record.updated_by as i64)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    row.as_ref()
        .map(row_to_resource)
        .transpose()?
        .ok_or_else(|| McpServiceError::NotFound(record.resource_key.clone()))
}

pub async fn delete_resource(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    server_id: u64,
    resource_key: &str,
) -> McpResult<McpResourceRecord> {
    let query = format!(
        r#"
        UPDATE ai_mcp_resource
        SET lifecycle_status = 4, deleted_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP
        WHERE tenant_id = $1 AND server_id = $2 AND resource_key = $3
          AND organization_id = $4 AND deleted_at IS NULL
        RETURNING {RESOURCE_SELECT}
        "#
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(server_id as i64)
        .bind(resource_key)
        .bind(organization_id as i64)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    row.as_ref()
        .map(row_to_resource)
        .transpose()?
        .ok_or_else(|| McpServiceError::NotFound(resource_key.to_string()))
}

/// App-facing prompt read: only rows the server currently serves.
///
/// The backend-admin listing does not use this predicate (see
/// [`list_prompts`]), because an operator has to see the disabled rows too.
const ENABLED_PROMPT_FILTER: &str = "enabled = TRUE AND lifecycle_status = 1";

/// Prompt list statement of one server.
///
/// `include_disabled = false` keeps the app predicate so the marketplace never
/// offers a prompt the server does not serve; `true` drops the `enabled` gate
/// for the backend-admin listing while still hiding soft-deleted rows, matching
/// the per-key `get_prompt` read the admin surface already uses.
fn prompt_list_sql(include_disabled: bool) -> String {
    let enabled_gate = if include_disabled {
        String::new()
    } else {
        format!(" AND {ENABLED_PROMPT_FILTER}")
    };
    format!(
        r#"
        SELECT {PROMPT_SELECT}
        FROM ai_mcp_prompt
        WHERE tenant_id = $1 AND server_id = $2 AND organization_id = $3
          AND deleted_at IS NULL{enabled_gate}
        ORDER BY created_at DESC, id DESC
        "#
    )
}

pub async fn list_prompts(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    server_id: u64,
    include_disabled: bool,
) -> McpResult<Vec<McpPromptRecord>> {
    let query = prompt_list_sql(include_disabled);
    let rows = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(server_id as i64)
        .bind(organization_id as i64)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    rows.iter().map(row_to_prompt).collect()
}

pub async fn get_prompt(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    server_id: u64,
    prompt_key: &str,
) -> McpResult<McpPromptRecord> {
    let query = format!(
        r#"
        SELECT {PROMPT_SELECT}
        FROM ai_mcp_prompt
        WHERE tenant_id = $1 AND server_id = $2 AND prompt_key = $3
          AND organization_id = $4 AND deleted_at IS NULL
        LIMIT 1
        "#
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(server_id as i64)
        .bind(prompt_key)
        .bind(organization_id as i64)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    row.as_ref()
        .map(row_to_prompt)
        .transpose()?
        .ok_or_else(|| McpServiceError::NotFound(prompt_key.to_string()))
}

pub async fn upsert_prompt(pool: &PgPool, record: McpPromptRecord) -> McpResult<McpPromptRecord> {
    let id = resolve_entity_id(record.id);
    let uuid = resolve_entity_uuid(&record.uuid);
    let arguments_schema_json =
        bind_json_string(&record.arguments_schema_json, "arguments_schema_json")?;
    let query = format!(
        r#"
        INSERT INTO ai_mcp_prompt (
            id, uuid, tenant_id, organization_id, server_id, connector_id, prompt_key, name,
            description, arguments_schema_json, enabled, lifecycle_status, version, created_by,
            updated_by
        ) SELECT $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15
        WHERE EXISTS (
            SELECT 1 FROM ai_mcp_server
            WHERE tenant_id = $3 AND organization_id = $4 AND id = $5 AND deleted_at IS NULL
        ) AND EXISTS (
            SELECT 1 FROM ai_mcp_connector
            WHERE tenant_id = $3 AND organization_id = $4 AND server_id = $5 AND id = $6
              AND deleted_at IS NULL
        )
        ON CONFLICT (tenant_id, server_id, prompt_key) DO UPDATE SET
            connector_id = EXCLUDED.connector_id,
            name = EXCLUDED.name,
            description = EXCLUDED.description,
            arguments_schema_json = EXCLUDED.arguments_schema_json,
            enabled = EXCLUDED.enabled,
            lifecycle_status = EXCLUDED.lifecycle_status,
            version = ai_mcp_prompt.version + 1,
            updated_by = EXCLUDED.updated_by,
            updated_at = CURRENT_TIMESTAMP,
            deleted_at = NULL
        WHERE ai_mcp_prompt.organization_id = EXCLUDED.organization_id
        RETURNING {PROMPT_SELECT}
        "#
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(id)
        .bind(uuid)
        .bind(record.tenant_id as i64)
        .bind(record.organization_id as i64)
        .bind(record.server_id as i64)
        .bind(record.connector_id as i64)
        .bind(&record.prompt_key)
        .bind(&record.name)
        .bind(&record.description)
        .bind(arguments_schema_json)
        .bind(record.enabled)
        .bind(record.lifecycle_status.as_db_code())
        .bind(record.version as i64)
        .bind(record.created_by as i64)
        .bind(record.updated_by as i64)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    row.as_ref()
        .map(row_to_prompt)
        .transpose()?
        .ok_or_else(|| McpServiceError::NotFound(record.prompt_key.clone()))
}

pub async fn delete_prompt(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    server_id: u64,
    prompt_key: &str,
) -> McpResult<McpPromptRecord> {
    let query = format!(
        r#"
        UPDATE ai_mcp_prompt
        SET lifecycle_status = 4, deleted_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP
        WHERE tenant_id = $1 AND server_id = $2 AND prompt_key = $3
          AND organization_id = $4 AND deleted_at IS NULL
        RETURNING {PROMPT_SELECT}
        "#
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(server_id as i64)
        .bind(prompt_key)
        .bind(organization_id as i64)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    row.as_ref()
        .map(row_to_prompt)
        .transpose()?
        .ok_or_else(|| McpServiceError::NotFound(prompt_key.to_string()))
}

/// Invocation page filtered and windowed by the store, returning the rows with
/// the filtered total.
///
/// `server_id` narrows to one server, `user_id` narrows to that owner (the
/// application surface binds the caller; the backend passes `None` for the
/// tenant-wide admin view) and `search` matches `target_key` (`ILIKE`, escaped
/// literal substring). A page past the end re-reads the first row of the same
/// filters so `pageInfo.totalItems` never depends on the requested page.
pub async fn list_invocations(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    server_id: Option<u64>,
    user_id: Option<u64>,
    search: Option<&str>,
    limit: i64,
    offset: i64,
) -> McpResult<(Vec<McpInvocationRecord>, i64)> {
    let server_id = server_id.map(|value| value as i64);
    let user_id = user_id.map(|value| value as i64);
    let keyword = keyword_like_pattern(search);
    let rows = sqlx::query(INVOCATION_PAGE_SQL)
        .bind(tenant_id as i64)
        .bind(server_id)
        .bind(user_id)
        .bind(keyword.clone())
        .bind(limit)
        .bind(offset)
        .bind(organization_id as i64)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    let (items, mut total) = map_page(rows, row_to_invocation)?;
    if items.is_empty() && offset > 0 {
        total = sqlx::query(INVOCATION_PAGE_SQL)
            .bind(tenant_id as i64)
            .bind(server_id)
            .bind(user_id)
            .bind(keyword)
            .bind(1_i64)
            .bind(0_i64)
            .bind(organization_id as i64)
            .fetch_optional(pool)
            .await
            .map_err(map_sqlx)?
            .map(|row| row.try_get::<i64, _>(LIST_TOTAL_SQL_COLUMN))
            .transpose()
            .map_err(map_sqlx)?
            .unwrap_or(0);
    }
    Ok((items, total))
}

pub async fn get_invocation_by_idempotency(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    idempotency_key: &str,
) -> McpResult<Option<McpInvocationRecord>> {
    let query = format!(
        r#"
        SELECT {INVOCATION_SELECT}
        FROM ai_mcp_invocation_log
        WHERE tenant_id = $1 AND organization_id = $3 AND idempotency_key = $2
        LIMIT 1
        "#
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(idempotency_key)
        .bind(organization_id as i64)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    row.as_ref().map(row_to_invocation).transpose()
}

pub async fn append_invocation(
    pool: &PgPool,
    record: McpInvocationRecord,
) -> McpResult<McpInvocationRecord> {
    if let Some(key) = record
        .idempotency_key
        .as_deref()
        .filter(|value| !value.is_empty())
    {
        if let Some(existing) = get_invocation_by_idempotency(
            pool,
            record.tenant_id,
            record.organization_id,
            key,
        )
        .await?
        {
            return Ok(existing);
        }
    }
    let id = resolve_entity_id(record.id);
    let uuid = resolve_entity_uuid(&record.uuid);
    let request_json = bind_json_string(&record.request_json, "request_json")?;
    let response_json = bind_optional_json_string(&record.response_json, "response_json")?;
    let query = format!(
        r#"
        INSERT INTO ai_mcp_invocation_log (
            id, uuid, tenant_id, organization_id, user_id, server_id, connector_id,
            invocation_kind, target_key, request_id, trace_id, idempotency_key, request_json,
            response_json, status, error_message, duration_ms
        ) SELECT
            $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17
        WHERE EXISTS (
            SELECT 1 FROM ai_mcp_server
            WHERE tenant_id = $3 AND organization_id = $4 AND id = $6 AND deleted_at IS NULL
        ) AND (
            $7::bigint IS NULL
            OR EXISTS (
                SELECT 1 FROM ai_mcp_connector
                WHERE tenant_id = $3 AND organization_id = $4 AND server_id = $6 AND id = $7
                  AND deleted_at IS NULL
            )
        )
        RETURNING {INVOCATION_SELECT}
        "#
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(id)
        .bind(uuid)
        .bind(record.tenant_id as i64)
        .bind(record.organization_id as i64)
        .bind(record.user_id as i64)
        .bind(record.server_id as i64)
        .bind(record.connector_id.map(|value| value as i64))
        .bind(record.invocation_kind.as_str())
        .bind(&record.target_key)
        .bind(&record.request_id)
        .bind(&record.trace_id)
        .bind(&record.idempotency_key)
        .bind(request_json)
        .bind(response_json)
        .bind(&record.status)
        .bind(&record.error_message)
        .bind(record.duration_ms.map(|value| value as i32))
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    row.as_ref()
        .map(row_to_invocation)
        .transpose()?
        .ok_or_else(|| McpServiceError::NotFound(format!("mcp server {}", record.server_id)))
}

/// Curated MCP shelves of one scope, each with its members in curation order.
///
/// Raw curation projection. Consumers must apply shelf and member server
/// visibility before returning it; the Admin surface reads
/// [`list_featured_shelves_admin`] for the governance columns.
pub async fn list_featured_shelves(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    scope: &str,
) -> McpResult<Vec<FeaturedShelfRecord>> {
    Ok(list_featured_shelves_admin(pool, tenant_id, organization_id, scope)
        .await?
        .into_iter()
        .map(|record| record.shelf)
        .collect())
}

/// Admin shelf rows in curation order: `sort_order` first, then newest first.
const FEATURED_SHELF_ADMIN_SQL: &str = r#"
    SELECT id, uuid, shelf_code, scope, kind, title, description, organization_id, created_by,
           title_locales_json::text AS title_locales_json,
           description_locales_json::text AS description_locales_json,
           artwork_url, sort_order, visibility,
           allowed_role_codes_json::text AS allowed_role_codes_json
    FROM ai_mcp_featured_shelf
    WHERE tenant_id = $1 AND scope = $2
      AND organization_id = $3 AND lifecycle_status = 1
    ORDER BY sort_order ASC, created_at DESC, id DESC
"#;

/// Members of the admin shelves: curated `sort_order` first, newest first on ties.
const FEATURED_SHELF_MEMBER_SQL: &str = r#"
    SELECT item.featured_id, item.item_key, item.sort_order,
           item.install_with_collection, item.display_name, item.display_description
    FROM ai_mcp_featured_shelf_item AS item
    JOIN ai_mcp_featured_shelf AS shelf ON shelf.id = item.featured_id
    WHERE shelf.tenant_id = $1 AND shelf.scope = $2
      AND shelf.organization_id = $3
      AND shelf.lifecycle_status = 1 AND item.lifecycle_status = 1
    ORDER BY item.sort_order ASC, item.created_at DESC, item.id DESC
"#;

/// Curated MCP shelves of one scope including the visibility and role columns
/// Admin edits.
///
/// The shelf rows carry the copy and the presentation kind, the member rows
/// carry the MCP `serverKey`s. The store reads them in two queries and groups
/// the members by shelf, so a catalog renders a collection without ever loading
/// a record it did not ask for.
///
/// Both statements keep the configured `sort_order` first and fall back to the
/// newest row (`created_at DESC, id DESC`) for ties, so shelves and members
/// without an explicit order are served newest-first.
pub async fn list_featured_shelves_admin(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    scope: &str,
) -> McpResult<Vec<FeaturedShelfAdminRecord>> {
    let shelf_rows = sqlx::query(FEATURED_SHELF_ADMIN_SQL)
        .bind(tenant_id as i64)
        .bind(scope)
        .bind(organization_id as i64)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;

    if shelf_rows.is_empty() {
        return Ok(Vec::new());
    }

    let item_rows = sqlx::query(FEATURED_SHELF_MEMBER_SQL)
        .bind(tenant_id as i64)
        .bind(scope)
        .bind(organization_id as i64)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;

    let mut items_by_shelf: BTreeMap<i64, Vec<FeaturedShelfItemRecord>> = BTreeMap::new();
    for row in item_rows.iter() {
        let featured_id: i64 = row.try_get("featured_id").map_err(map_sqlx)?;
        items_by_shelf
            .entry(featured_id)
            .or_default()
            .push(FeaturedShelfItemRecord {
                item_key: row.try_get("item_key").map_err(map_sqlx)?,
                sort_order: row.try_get("sort_order").map_err(map_sqlx)?,
                install_with_collection: row
                    .try_get("install_with_collection")
                    .map_err(map_sqlx)?,
                display_name: row.try_get("display_name").map_err(map_sqlx)?,
                display_description: row.try_get("display_description").map_err(map_sqlx)?,
            });
    }

    let mut shelves = Vec::with_capacity(shelf_rows.len());
    for row in shelf_rows.iter() {
        let id: i64 = row.try_get("id").map_err(map_sqlx)?;
        let title_locales: String = row.try_get("title_locales_json").map_err(map_sqlx)?;
        let description_locales: String =
            row.try_get("description_locales_json").map_err(map_sqlx)?;
        let allowed_role_codes: String =
            row.try_get("allowed_role_codes_json").map_err(map_sqlx)?;
        shelves.push(FeaturedShelfAdminRecord {
            shelf: FeaturedShelfRecord {
                id: id.to_string(),
                uuid: row.try_get("uuid").map_err(map_sqlx)?,
                shelf_code: row.try_get("shelf_code").map_err(map_sqlx)?,
                scope: row.try_get("scope").map_err(map_sqlx)?,
                kind: row.try_get("kind").map_err(map_sqlx)?,
                title: row.try_get("title").map_err(map_sqlx)?,
                description: row.try_get("description").map_err(map_sqlx)?,
                title_locales: parse_json_value(&title_locales, "featured title locales")?,
                description_locales: parse_json_value(
                    &description_locales,
                    "featured description locales",
                )?,
                artwork_url: row.try_get("artwork_url").map_err(map_sqlx)?,
                sort_order: row.try_get("sort_order").map_err(map_sqlx)?,
                items: items_by_shelf.remove(&id).unwrap_or_default(),
            },
            visibility: row.try_get("visibility").map_err(map_sqlx)?,
            allowed_role_codes: string_list_from_json(
                &allowed_role_codes,
                "featured allowed role codes",
            )?,
            organization_id: row.try_get::<i64, _>("organization_id").map_err(map_sqlx)? as u64,
            created_by: row.try_get::<i64, _>("created_by").map_err(map_sqlx)? as u64,
        });
    }
    Ok(shelves)
}

/// Place or replace one shelf and its whole member set.
///
/// The shelf row is upserted on `(tenant, scope, shelf_code)`, then the member
/// set is replaced: members still listed are updated, members no longer listed
/// are removed, and a removal is the same request as an edit. Everything runs in
/// one transaction so a reader never sees a shelf with half of its members.
pub async fn upsert_featured_shelf(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    command: &UpsertFeaturedShelfCommand,
) -> McpResult<FeaturedShelfAdminRecord> {
    let mut tx = pool.begin().await.map_err(map_sqlx)?;
    let visibility = command.visibility.as_deref().unwrap_or("public");
    let roles = string_list_to_json(
        &normalize_allowed_role_codes(&command.allowed_role_codes),
        "featured shelf roles",
    )?;
    let title_locales =
        json_value_to_string(command.title_locales.clone(), "featured title locales")?;
    let description_locales = json_value_to_string(
        command.description_locales.clone(),
        "featured description locales",
    )?;

    let row = sqlx::query(
        r#"
        INSERT INTO ai_mcp_featured_shelf (
            id, uuid, tenant_id, organization_id, shelf_code, scope, kind, title, description,
            title_locales_json, description_locales_json, artwork_url, sort_order, visibility,
            allowed_role_codes_json, version, created_by, updated_by
        )
        VALUES ($1, $2, $3, $16, $4, $5, $6, $7, $8, $9::jsonb, $10::jsonb, $11, $12, $13,
                $14::jsonb, 1, $15, $15)
        ON CONFLICT (tenant_id, organization_id, scope, shelf_code) DO UPDATE SET
            kind = EXCLUDED.kind,
            title = EXCLUDED.title,
            description = EXCLUDED.description,
            title_locales_json = EXCLUDED.title_locales_json,
            description_locales_json = EXCLUDED.description_locales_json,
            artwork_url = EXCLUDED.artwork_url,
            sort_order = EXCLUDED.sort_order,
            visibility = EXCLUDED.visibility,
            allowed_role_codes_json = EXCLUDED.allowed_role_codes_json,
            lifecycle_status = 1,
            deleted_at = NULL,
            version = ai_mcp_featured_shelf.version + 1,
            updated_at = CURRENT_TIMESTAMP,
            updated_by = EXCLUDED.updated_by
        RETURNING id, uuid, shelf_code, scope, kind, title, description, organization_id, created_by,
                  title_locales_json::text AS title_locales_json,
                  description_locales_json::text AS description_locales_json,
                  artwork_url, sort_order, visibility,
                  allowed_role_codes_json::text AS allowed_role_codes_json
        "#,
    )
    .bind(new_mcp_snowflake_id() as i64)
    .bind(new_mcp_uuid())
    .bind(tenant_id as i64)
    .bind(command.shelf_code.trim())
    .bind(FEATURED_MCP_SCOPE)
    .bind(command.kind.as_str())
    .bind(command.title.trim())
    .bind(command.description.as_deref())
    .bind(title_locales)
    .bind(description_locales)
    .bind(command.artwork_url.as_deref())
    .bind(command.sort_order)
    .bind(visibility)
    .bind(roles)
    .bind(operator_id as i64)
    .bind(organization_id as i64)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_sqlx)?;

    let shelf_id: i64 = row.try_get("id").map_err(map_sqlx)?;

    // Replace the member set: delete what the command no longer lists, then
    // upsert the rest in its own order.
    let keys: Vec<String> = command
        .members
        .iter()
        .map(|member| member.item_key.trim().to_string())
        .collect();
    sqlx::query(
        r#"
        DELETE FROM ai_mcp_featured_shelf_item
        WHERE featured_id = $1 AND item_key <> ALL($2::text[])
        "#,
    )
    .bind(shelf_id)
    .bind(keys.as_slice())
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;

    for member in &command.members {
        sqlx::query(
            r#"
            INSERT INTO ai_mcp_featured_shelf_item (
                id, uuid, tenant_id, featured_id, item_key, display_name,
                display_description, sort_order, install_with_collection, version,
                created_by, updated_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, 1, $10, $10)
            ON CONFLICT (featured_id, item_key) DO UPDATE SET
                display_name = EXCLUDED.display_name,
                display_description = EXCLUDED.display_description,
                sort_order = EXCLUDED.sort_order,
                install_with_collection = EXCLUDED.install_with_collection,
                lifecycle_status = 1,
                deleted_at = NULL,
                version = ai_mcp_featured_shelf_item.version + 1,
                updated_at = CURRENT_TIMESTAMP,
                updated_by = EXCLUDED.updated_by
            "#,
        )
        .bind(new_mcp_snowflake_id() as i64)
        .bind(new_mcp_uuid())
        .bind(tenant_id as i64)
        .bind(shelf_id)
        .bind(member.item_key.trim())
        .bind(member.display_name.as_deref())
        .bind(member.display_description.as_deref())
        .bind(member.sort_order)
        .bind(member.install_with_collection)
        .bind(operator_id as i64)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx)?;
    }

    tx.commit().await.map_err(map_sqlx)?;

    let title_locales: String = row.try_get("title_locales_json").map_err(map_sqlx)?;
    let description_locales: String = row.try_get("description_locales_json").map_err(map_sqlx)?;
    let allowed_role_codes: String = row.try_get("allowed_role_codes_json").map_err(map_sqlx)?;
    let mut items: Vec<FeaturedShelfItemRecord> = command
        .members
        .iter()
        .map(|member| FeaturedShelfItemRecord {
            item_key: member.item_key.trim().to_string(),
            sort_order: member.sort_order,
            install_with_collection: member.install_with_collection,
            display_name: member.display_name.clone(),
            display_description: member.display_description.clone(),
        })
        .collect();
    items.sort_by(|left, right| {
        left.sort_order
            .cmp(&right.sort_order)
            .then_with(|| left.item_key.cmp(&right.item_key))
    });
    Ok(FeaturedShelfAdminRecord {
        shelf: FeaturedShelfRecord {
            id: shelf_id.to_string(),
            uuid: row.try_get("uuid").map_err(map_sqlx)?,
            shelf_code: row.try_get("shelf_code").map_err(map_sqlx)?,
            scope: row.try_get("scope").map_err(map_sqlx)?,
            kind: row.try_get("kind").map_err(map_sqlx)?,
            title: row.try_get("title").map_err(map_sqlx)?,
            description: row.try_get("description").map_err(map_sqlx)?,
            title_locales: parse_json_value(&title_locales, "featured title locales")?,
            description_locales: parse_json_value(
                &description_locales,
                "featured description locales",
            )?,
            artwork_url: row.try_get("artwork_url").map_err(map_sqlx)?,
            sort_order: row.try_get("sort_order").map_err(map_sqlx)?,
            items,
        },
        visibility: row.try_get("visibility").map_err(map_sqlx)?,
        allowed_role_codes: string_list_from_json(
            &allowed_role_codes,
            "featured allowed role codes",
        )?,
        organization_id: row.try_get::<i64, _>("organization_id").map_err(map_sqlx)? as u64,
        created_by: row.try_get::<i64, _>("created_by").map_err(map_sqlx)? as u64,
    })
}

/// Remove one shelf and its members in one transaction.
///
/// A missing shelf is a no-op, which makes the delete idempotent just like the
/// PUT that replaced the member set.
pub async fn delete_featured_shelf(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    scope: &str,
    shelf_code: &str,
) -> McpResult<()> {
    let mut tx = pool.begin().await.map_err(map_sqlx)?;
    sqlx::query(
        r#"
        DELETE FROM ai_mcp_featured_shelf_item
        WHERE featured_id IN (
            SELECT id FROM ai_mcp_featured_shelf
            WHERE tenant_id = $1 AND scope = $2 AND shelf_code = $3
              AND organization_id = $4
        )
        "#,
    )
    .bind(tenant_id as i64)
    .bind(scope)
    .bind(shelf_code)
    .bind(organization_id as i64)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    sqlx::query(
        "DELETE FROM ai_mcp_featured_shelf WHERE tenant_id = $1 AND scope = $2 AND shelf_code = $3 AND organization_id = $4",
    )
    .bind(tenant_id as i64)
    .bind(scope)
    .bind(shelf_code)
    .bind(organization_id as i64)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    tx.commit().await.map_err(map_sqlx)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn normalized(sql: &str) -> String {
        sql.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// The filter block of an admin server statement from the category
    /// predicate through the lifecycle narrowing; the page statement continues
    /// with its `ORDER BY`, the summary ends after the same predicate.
    fn server_filter_predicates(sql: &str) -> String {
        let normalized = normalized(sql);
        let start = normalized
            .find("AND ($2::text IS NULL")
            .unwrap_or_else(|| panic!("missing server filter predicate in `{normalized}`"));
        let end = normalized[start..]
            .find("ORDER BY")
            .map(|offset| start + offset)
            .unwrap_or(normalized.len());
        normalized[start..end].trim().to_string()
    }

    /// The catalog filter is a literal SQL clause, so it is pinned to the
    /// contract's active lifecycle code to keep the two in step.
    #[test]
    fn catalog_visibility_selects_active_rows_only() {
        let expected = format!(
            "deleted_at IS NULL AND lifecycle_status = {}",
            McpLifecycleStatus::Active.as_db_code()
        );
        assert_eq!(CATALOG_VISIBLE_FILTER, expected);
        assert_ne!(ACTIVE_ENTITY_FILTER, CATALOG_VISIBLE_FILTER);
    }

    /// Both category listings read the same table; the pair of predicates is
    /// what keeps the marketplace taxonomy active-only while the admin still
    /// sees drafts. Pinning the split here keeps a later edit from collapsing
    /// the two callers back onto one predicate.
    #[test]
    fn category_listings_keep_the_catalog_admin_split() {
        let catalog = format!(
            "FROM ai_mcp_server_category\n        WHERE tenant_id = $1 AND organization_id = $2 AND {CATALOG_VISIBLE_FILTER}"
        );
        let admin = format!(
            "FROM ai_mcp_server_category\n        WHERE tenant_id = $1 AND organization_id = $2 AND {ACTIVE_ENTITY_FILTER}"
        );
        assert!(catalog.contains("lifecycle_status = 1"));
        assert!(admin.contains("lifecycle_status <> 4"));
        assert_ne!(catalog, admin);
    }

    /// Every catalog read of `ai_mcp_server` shares one visibility rule: rows
    /// scoped to `tenant`/`public`, rows scoped to the caller's organization and
    /// rows scoped to the owner. Pinning the helper output keeps a later edit
    /// from rewording the rule in only one of the catalog statements.
    #[test]
    fn catalog_visibility_scope_has_three_branches() {
        let predicate = catalog_visibility_scope("$7", "$8");
        assert!(predicate.contains("(visibility IN ('tenant', 'public')"));
        assert!(predicate.contains("(visibility = 'organization' AND organization_id = $7)"));
        assert!(predicate.contains("(visibility = 'private' AND owner_user_id = $8)"));
    }

    /// The catalog server page scopes visibility to the caller, while the admin
    /// page stays tenant-wide on purpose: a mis-scoped row is exactly what an
    /// admin needs to see.
    #[test]
    fn catalog_server_page_scopes_visibility_to_the_caller() {
        let page = normalized(CATALOG_SERVER_PAGE_SQL);
        assert!(page.contains(&normalized(&catalog_visibility_scope("$2", "$3"))));
        assert!(page.contains("organization_id = $2"));
        assert!(page.contains("owner_user_id = $3"));

        let admin = normalized(SERVER_PAGE_SQL);
        assert!(!admin.contains("visibility IN ('tenant', 'public')"));
        assert!(!admin.contains("visibility = 'organization'"));
        assert!(!admin.contains("visibility = 'private'"));
    }

    /// The by-key catalog read has to use the same lifecycle gate and scope as
    /// the catalog list, otherwise a guessed `server_key` bypasses the list.
    #[test]
    fn catalog_server_get_scopes_visibility_to_the_caller() {
        let get = normalized(&catalog_server_get_sql());
        assert!(get.contains(&normalized(&catalog_visibility_scope("$2", "$3"))));
        assert!(get.contains(&normalized(CATALOG_VISIBLE_FILTER)));
        assert!(get.contains("tenant_id = $1"));
        assert!(get.contains("organization_id = $2"));
        assert!(get.contains("owner_user_id = $3"));
        assert!(get.contains("server_key = $4"));
        assert!(get.contains(&normalized(SERVER_SELECT)));
    }

    /// The by-id parent guard of the app-facing sub-resource reads has to carry
    /// the same three-branch visibility predicate and lifecycle gate as the
    /// by-key catalog read, on the same bind parameters, or a known
    /// `server_id` reaches the tools/resources/prompts of a hidden server.
    #[test]
    fn catalog_server_get_by_id_scopes_visibility_to_the_caller() {
        let by_id = normalized(&catalog_server_get_by_id_sql());
        let get = normalized(&catalog_server_get_sql());
        let scope = normalized(&catalog_visibility_scope("$2", "$3"));

        for statement in [&by_id, &get] {
            assert!(statement.contains(&scope));
            assert!(statement.contains(&normalized(CATALOG_VISIBLE_FILTER)));
            assert!(!statement.contains(&normalized(ACTIVE_ENTITY_FILTER)));
            assert!(statement.contains("tenant_id = $1"));
            assert!(statement.contains("organization_id = $2"));
            assert!(statement.contains("owner_user_id = $3"));
        }

        assert!(by_id.contains("id = $4"));
        assert!(by_id.contains(&normalized(SERVER_SELECT)));
        assert!(get.contains("server_key = $4"));
        assert!(get.contains(&normalized(SERVER_SELECT)));
    }

    /// The paged listings must push the page window and the filtered total
    /// into the store: `COUNT(*) OVER()` after the predicates, then
    /// `LIMIT`/`OFFSET`. Selecting every row and slicing it in memory is the
    /// contract violation this pins against.
    ///
    /// The catalog page inserts the caller scope as `$2`/`$3`, so its filter
    /// and window parameters shift by two relative to the admin page.
    #[test]
    fn paged_server_queries_count_filter_and_window_in_the_store() {
        for (sql, window, category, keyword, policy_predicate) in [
            (
                SERVER_PAGE_SQL,
                "LIMIT $6 OFFSET $7",
                "$2",
                "$4",
                "cardinality($3::text[]) = 0",
            ),
            (
                CATALOG_SERVER_PAGE_SQL,
                "LIMIT $8 OFFSET $9",
                "$4",
                "$7",
                "$5::boolean = FALSE",
            ),
        ] {
            assert!(sql.contains("COUNT(*) OVER()"));
            assert!(sql.contains(LIST_TOTAL_SQL_COLUMN));
            assert!(sql.contains(window));
            assert!(sql.contains(&format!("LOWER(category_code) = {category}")));
            assert!(sql.contains(policy_predicate));
            assert!(sql.contains("role_restricted = FALSE"));
            assert!(sql.contains("ai_mcp_visibility_grant"));
            assert!(sql.contains(&format!("LOWER(server_key) LIKE {keyword}")));
            assert!(sql.contains(&format!("LOWER(name) LIKE {keyword}")));
            assert!(sql.contains(&format!("LOWER(COALESCE(description, '')) LIKE {keyword}")));
            assert!(sql.contains(&format!("LOWER(tags_json::text) LIKE {keyword}")));
            assert!(normalized(sql).contains(&normalized(SERVER_SELECT)));
        }
        assert!(normalized(SERVER_PAGE_SQL).contains("ORDER BY created_at DESC, id DESC"));
    }

    /// The header summary is one aggregate over the same filtered set as the
    /// admin server page: every filter predicate is the list's, the resolved
    /// organization stays an exact equality, and no page window is present so
    /// the counts cover all pages. `active`/`disabled` filter on the lifecycle
    /// codes inside that same set.
    #[test]
    fn server_summary_aggregates_the_list_filter_set_without_a_page_window() {
        let summary = normalized(SERVER_SUMMARY_SQL);
        let page = normalized(SERVER_PAGE_SQL);
        assert_eq!(
            server_filter_predicates(SERVER_SUMMARY_SQL),
            server_filter_predicates(SERVER_PAGE_SQL),
            "the summary must keep the list's category, role, keyword and lifecycle predicates"
        );
        assert!(page.contains("organization_id = $8"));
        assert!(summary.contains("organization_id = $6"));
        for sql in [&page, &summary] {
            assert!(
                sql.contains("tenant_id = $1 AND deleted_at IS NULL AND lifecycle_status <> 4")
            );
            assert!(sql.contains("role_restricted = FALSE"));
            assert!(sql.contains("ai_mcp_visibility_grant preview_grant"));
            assert!(sql.contains("LOWER(server_key) LIKE $4"));
            assert!(sql.contains("LOWER(tags_json::text) LIKE $4"));
            assert!(sql.contains("($5::smallint IS NULL OR lifecycle_status = $5)"));
        }
        assert_eq!(summary.matches("FROM ai_mcp_server").count(), 1);
        assert!(summary.contains("COUNT(*) AS total"));
        assert!(summary.contains("COUNT(*) FILTER (WHERE lifecycle_status = 1) AS active"));
        assert!(summary.contains("COUNT(*) FILTER (WHERE lifecycle_status = 2) AS disabled"));
        assert!(!summary.contains("LIMIT "));
        assert!(!summary.contains("OFFSET "));
        assert!(!summary.contains("ORDER BY"));
    }

    /// The invocation list must be one static statement whose nullable binds
    /// express the `server_id`, owner `user_id` and keyword filters, so the
    /// store owns filtering, the page window and the filtered total. Four
    /// hand-written variants (and a separate count query) are exactly the
    /// duplication that let `pageInfo` describe something other than the
    /// filtered set.
    ///
    /// The exact clause is pinned so the bind order cannot drift: `$1` tenant,
    /// `$2` optional server, `$3` optional owner, `$4` optional keyword,
    /// `$5`/`$6` the page window and `$7` the resolved organization scope.
    #[test]
    fn paged_invocation_query_counts_filters_and_windows_in_the_store() {
        let sql = normalized(INVOCATION_PAGE_SQL);
        assert!(sql.contains("COUNT(*) OVER()"));
        assert!(sql.contains(LIST_TOTAL_SQL_COLUMN));
        assert!(sql.contains(&normalized(INVOCATION_SELECT)));
        assert_eq!(
            sql.matches("FROM ai_mcp_invocation_log").count(),
            1,
            "the invocation page must be one static statement"
        );
        assert!(sql.contains(&normalized(
            "WHERE tenant_id = $1
             AND organization_id = $7
             AND ($2::bigint IS NULL OR server_id = $2)
             AND ($3::bigint IS NULL OR user_id = $3)
             AND ($4::text IS NULL OR target_key ILIKE $4)
             ORDER BY invoked_at DESC, id DESC
             LIMIT $5 OFFSET $6"
        )));
    }

    #[test]
    fn paged_category_queries_count_filter_and_window_in_the_store() {
        // The admin page carries the lifecycle narrowing as `$4`, so its
        // window shifts to `$5`/`$6`; the catalog page keeps `$4`/`$5`.
        for (sql, window) in [
            (CATEGORY_PAGE_SQL, "LIMIT $5 OFFSET $6"),
            (CATALOG_CATEGORY_PAGE_SQL, "LIMIT $4 OFFSET $5"),
        ] {
            assert!(sql.contains("COUNT(*) OVER()"));
            assert!(sql.contains(LIST_TOTAL_SQL_COLUMN));
            assert!(sql.contains(window));
            assert!(sql.contains("LOWER(category_code) = $2"));
            assert!(sql.contains("LOWER(category_code) LIKE $3"));
            assert!(sql.contains("LOWER(name) LIKE $3"));
            assert!(sql.contains("LOWER(COALESCE(description, '')) LIKE $3"));
            assert!(normalized(sql).contains(&normalized(CATEGORY_SELECT)));
        }
        assert!(CATEGORY_PAGE_SQL.contains("($4::smallint IS NULL OR lifecycle_status = $4)"));
        assert!(normalized(CATEGORY_PAGE_SQL)
            .contains("ORDER BY sort_order ASC, created_at DESC, id DESC"));
    }

    /// Every backend-admin list defaults to the newest row first. A configured
    /// `sort_order`/`sort_weight` stays the leading key and the newest row
    /// (`created_at DESC, id DESC`) breaks its ties; the invocation list is
    /// already newest-first by its invocation timestamp.
    #[test]
    fn admin_list_queries_default_to_newest_first_with_configured_sort_first() {
        let expected = [
            (
                normalized(SERVER_PAGE_SQL),
                "ORDER BY created_at DESC, id DESC",
            ),
            (
                normalized(CONNECTOR_PAGE_SQL),
                "ORDER BY created_at DESC, id DESC",
            ),
            (
                normalized(CATEGORY_PAGE_SQL),
                "ORDER BY sort_order ASC, created_at DESC, id DESC",
            ),
            (
                normalized(&tool_list_sql(true)),
                "ORDER BY sort_weight ASC, created_at DESC, id DESC",
            ),
            (
                normalized(&resource_list_sql(true)),
                "ORDER BY created_at DESC, id DESC",
            ),
            (
                normalized(&prompt_list_sql(true)),
                "ORDER BY created_at DESC, id DESC",
            ),
            (
                normalized(FEATURED_SHELF_ADMIN_SQL),
                "ORDER BY sort_order ASC, created_at DESC, id DESC",
            ),
            (
                normalized(FEATURED_SHELF_MEMBER_SQL),
                "ORDER BY item.sort_order ASC, item.created_at DESC, item.id DESC",
            ),
        ];
        for (sql, order_by) in expected {
            assert!(sql.contains(order_by), "expected `{order_by}` in `{sql}`");
        }
        assert!(normalized(INVOCATION_PAGE_SQL).contains("ORDER BY invoked_at DESC, id DESC"));
    }

    /// The bulk enable/disable commands must stay single statements keyed on
    /// tenant + source status, so "close all" never degrades into one update
    /// per row and a repeated call is a no-op.
    #[test]
    fn bulk_status_statements_flip_one_source_status_in_one_statement() {
        assert!(SERVER_PAGE_SQL.contains("($5::smallint IS NULL OR lifecycle_status = $5)"));
        for sql in [SERVER_SET_STATUS_SQL, CATEGORY_SET_STATUS_SQL] {
            assert_eq!(
                sql.matches("UPDATE ai_mcp_").count(),
                1,
                "the bulk flip must be one statement"
            );
            assert!(sql.contains("tenant_id = $1"));
            assert!(sql.contains("deleted_at IS NULL"));
            assert!(sql.contains("lifecycle_status = $2"));
            assert!(sql.contains("lifecycle_status = $3"));
            assert!(sql.contains("version = version + 1"));
        }
        assert!(SERVER_SET_STATUS_SQL.contains("LOWER(category_code) = $4"));
        assert!(
            !CATEGORY_SET_STATUS_SQL.contains("tenant_id IN (0, $1)"),
            "bulk category flips must never move shared platform rows"
        );
    }

    /// The admin connector listing must push the keyword, the filtered total and
    /// the page window into the store instead of loading every connector of the
    /// server and slicing it in the route layer.
    #[test]
    fn paged_connector_query_counts_filters_and_windows_in_the_store() {
        let sql = normalized(CONNECTOR_PAGE_SQL);
        assert!(sql.contains("COUNT(*) OVER()"));
        assert!(sql.contains(LIST_TOTAL_SQL_COLUMN));
        assert!(sql.contains("LIMIT $5 OFFSET $6"));
        assert!(sql.contains("tenant_id = $1"));
        assert!(sql.contains("server_id = $2"));
        assert!(sql.contains("organization_id = $3"));
        assert!(sql.contains(ACTIVE_ENTITY_FILTER));
        assert!(sql.contains("($4::text IS NULL OR LOWER(connector_key) LIKE $4)"));
        assert!(sql.contains("ORDER BY created_at DESC, id DESC"));
        assert!(sql.contains(&normalized(CONNECTOR_SELECT)));
    }

    /// The catalog half of each paged pair keeps the marketplace predicate and
    /// the admin half keeps the admin predicate; the two must not collapse.
    #[test]
    fn paged_listings_keep_the_catalog_admin_split() {
        assert!(SERVER_PAGE_SQL.contains(ACTIVE_ENTITY_FILTER));
        assert!(!SERVER_PAGE_SQL.contains(CATALOG_VISIBLE_FILTER));
        assert!(CATALOG_SERVER_PAGE_SQL.contains(CATALOG_VISIBLE_FILTER));
        assert!(!CATALOG_SERVER_PAGE_SQL.contains(ACTIVE_ENTITY_FILTER));

        assert!(CATEGORY_PAGE_SQL.contains(ACTIVE_ENTITY_FILTER));
        assert!(!CATEGORY_PAGE_SQL.contains(CATALOG_VISIBLE_FILTER));
        assert!(CATALOG_CATEGORY_PAGE_SQL.contains(CATALOG_VISIBLE_FILTER));
        assert!(!CATALOG_CATEGORY_PAGE_SQL.contains(ACTIVE_ENTITY_FILTER));
    }

    #[test]
    fn keyword_pattern_is_a_lowercased_escaped_contains_match() {
        assert_eq!(keyword_like_pattern(None), None);
        assert_eq!(keyword_like_pattern(Some("   ")), None);
        assert_eq!(
            keyword_like_pattern(Some(" OCR ")),
            Some("%ocr%".to_string())
        );
        assert_eq!(
            keyword_like_pattern(Some("100%_done")),
            Some("%100\\%\\_done%".to_string())
        );
        assert_eq!(
            keyword_like_pattern(Some("a\\b")),
            Some("%a\\\\b%".to_string())
        );
    }

    /// One catalog entry row before nesting: only the fields the assembler
    /// touches are meaningful here.
    fn catalog_entry(id: u64, entry_key: &str) -> McpCatalogEntryRecord {
        McpCatalogEntryRecord {
            id,
            uuid: format!("uuid-{id}"),
            tenant_id: 100_001,
            organization_id: 0,
            entry_key: entry_key.to_string(),
            name: entry_key.to_string(),
            vendor: String::new(),
            category_code: None,
            category_name: None,
            icon_ref: None,
            homepage: None,
            summary: None,
            description: None,
            tags: Vec::new(),
            auth: serde_json::Value::Null,
            prompt_variables: serde_json::Value::Null,
            featured: false,
            published: true,
            sort_order: 0,
            lifecycle_status: McpLifecycleStatus::Active,
            version: 0,
            created_at: String::new(),
            updated_at: String::new(),
            created_by: 0,
            updated_by: 0,
            servers: Vec::new(),
            prompts: Vec::new(),
        }
    }

    fn catalog_server(server_key: &str) -> McpCatalogServerRecord {
        McpCatalogServerRecord {
            server_key: server_key.to_string(),
            server_name: server_key.to_string(),
            url: None,
            transport: McpTransportKind::StreamableHttp,
            command: None,
            args: serde_json::json!([]),
            headers: serde_json::json!({}),
            env: serde_json::json!({}),
            oauth_resource: None,
            oauth_token_env: None,
            credential_bindings: serde_json::json!({}),
            header_credential_bindings: serde_json::json!({}),
            sort_order: 0,
        }
    }

    fn catalog_prompt(prompt_key: &str) -> McpCatalogPromptRecord {
        McpCatalogPromptRecord {
            prompt_key: prompt_key.to_string(),
            server_key: None,
            title: prompt_key.to_string(),
            text: String::new(),
            sort_order: 0,
        }
    }

    /// Nesting is a pure in-memory step over the two batched child queries: the
    /// page order is preserved, and the child lists keep the order the store
    /// returned (its `ORDER BY` is the sort contract the market renders).
    #[test]
    fn catalog_entries_nest_children_in_page_and_store_order() {
        let entries = vec![catalog_entry(2, "zulu"), catalog_entry(1, "alpha")];
        let servers = vec![
            (1, catalog_server("first")),
            (2, catalog_server("second")),
            (1, catalog_server("third")),
        ];
        let prompts = vec![(2, catalog_prompt("only"))];

        let assembled = assemble_catalog_entries(entries, servers, prompts);

        assert_eq!(
            assembled
                .iter()
                .map(|entry| entry.entry_key.as_str())
                .collect::<Vec<_>>(),
            vec!["zulu", "alpha"]
        );
        assert_eq!(
            assembled[0]
                .servers
                .iter()
                .map(|server| server.server_key.as_str())
                .collect::<Vec<_>>(),
            vec!["second"]
        );
        assert_eq!(assembled[0].prompts.len(), 1);
        assert_eq!(assembled[0].prompts[0].prompt_key, "only");
        assert_eq!(
            assembled[1]
                .servers
                .iter()
                .map(|server| server.server_key.as_str())
                .collect::<Vec<_>>(),
            vec!["first", "third"]
        );
        assert!(assembled[1].prompts.is_empty());
    }

    /// A child row whose entry was deleted between the two statements belongs
    /// to no page entry; it is dropped instead of creating a phantom entry.
    #[test]
    fn catalog_children_of_unknown_entries_are_dropped() {
        let assembled = assemble_catalog_entries(
            vec![catalog_entry(1, "alpha")],
            vec![(1, catalog_server("kept")), (9, catalog_server("orphan"))],
            vec![(9, catalog_prompt("orphan"))],
        );

        assert_eq!(assembled.len(), 1);
        assert_eq!(assembled[0].servers.len(), 1);
        assert_eq!(assembled[0].servers[0].server_key, "kept");
        assert!(assembled[0].prompts.is_empty());
    }

    /// The JSON passthrough fields degrade to their empty shape instead of
    /// failing the marketplace read; a string-list column drops non-string
    /// items rather than rejecting the whole entry.
    #[test]
    fn catalog_json_passthrough_defaults_to_the_empty_shape() {
        assert_eq!(
            json_object_or_empty(None),
            serde_json::json!({}),
            "an absent object column becomes an empty object"
        );
        assert_eq!(
            json_object_or_empty(Some(serde_json::json!(["not", "an", "object"]))),
            serde_json::json!({}),
            "a non-object column becomes an empty object"
        );
        assert_eq!(
            json_array_or_empty(None),
            serde_json::json!([]),
            "an absent array column becomes an empty array"
        );
        assert_eq!(
            json_array_or_empty(Some(serde_json::json!({ "not": "an array" }))),
            serde_json::json!([]),
            "a non-array column becomes an empty array"
        );
        assert_eq!(string_list_or_empty(None), Vec::<String>::new());
        assert_eq!(
            string_list_or_empty(Some(serde_json::json!(["legal", 7, null, "search"]))),
            vec!["legal".to_string(), "search".to_string()],
            "non-string tag items are dropped"
        );
    }

    /// A seeded transport outside the known set must not fail the read: it
    /// degrades to the default remote mount.
    #[test]
    fn catalog_transport_falls_back_to_streamable_http() {
        assert_eq!(
            map_catalog_transport("stdio"),
            McpTransportKind::Stdio,
            "a known transport is preserved"
        );
        assert_eq!(
            map_catalog_transport("websocket-something"),
            McpTransportKind::StreamableHttp
        );
    }

    /// The list serves what the market publishes (`published`, active, not
    /// soft-deleted) with the filtered total and the page window in the store;
    /// the by-key read must keep drafts readable, so it may not repeat the
    /// `published` predicate.
    ///
    /// The page resolves the category label with one `ROW_NUMBER()` join and
    /// matches the keyword with a single folded `ILIKE`, which the pg_trgm GIN
    /// index from migration 0008 can serve; the by-key read keeps the correlated
    /// label lookup because it reads one row.
    #[test]
    fn catalog_entry_statements_gate_published_and_scope_tenant() {
        let page = normalized(CATALOG_ENTRY_PAGE_SQL);
        let get = normalized(&catalog_entry_get_sql());

        assert!(page.contains("COUNT(*) OVER()"));
        assert!(page.contains(LIST_TOTAL_SQL_COLUMN));
        assert!(page.contains("entry.tenant_id = $1"));
        assert!(page.contains("entry.deleted_at IS NULL"));
        assert!(page.contains("entry.lifecycle_status = 1"));
        assert!(page.contains("entry.published = TRUE"));
        assert!(
            page.contains("entry.organization_id = $2::bigint"),
            "the page binds the caller's exact organization tier"
        );
        assert!(
            page.contains("entry.organization_id = 0 AND $2::bigint <> 0 AND NOT EXISTS"),
            "an organization login keeps the tenant-global catalog through the declared shadowed fallback"
        );
        assert!(
            page.contains("own_entry.organization_id = $2::bigint")
                && page.contains("own_entry.entry_key = entry.entry_key"),
            "a live published organization row shadows the tenant-global entry with the same key"
        );
        assert!(
            !page.contains("(entry.organization_id = 0 OR entry.organization_id = $2)"),
            "the page must not widen to an unshadowed union of both tiers"
        );
        assert!(page.contains("LOWER(entry.category_code) = $3"));
        assert!(page.contains("$4::text IS NULL"));
        assert!(page.contains(&normalized(
            "(coalesce(entry.entry_key, '') || ' ' || coalesce(entry.name, '') || ' ' \
             || coalesce(entry.vendor, '') || ' ' || coalesce(entry.summary, '') || ' ' \
             || coalesce(entry.description, '') || ' ' || coalesce(entry.tags_json::text, '')) ILIKE $4"
        )));
        for branch in [
            "LOWER(entry.entry_key) LIKE",
            "LOWER(entry.name) LIKE",
            "LOWER(COALESCE(entry.vendor, '')) LIKE",
            "LOWER(COALESCE(entry.summary, '')) LIKE",
            "LOWER(COALESCE(entry.description, '')) LIKE",
            "LOWER(COALESCE(entry.tags_json::text, '')) LIKE",
        ] {
            assert!(
                !page.contains(branch),
                "the keyword must be one folded ILIKE, not a per-column branch: {branch}"
            );
        }
        assert!(page.contains("ORDER BY entry.sort_order ASC, entry.entry_key ASC"));
        assert!(page.contains("LIMIT $5 OFFSET $6"));
        assert!(page.contains("category.name AS category_name"));
        assert!(page.contains("LEFT JOIN ("));
        assert!(page.contains(
            "ROW_NUMBER() OVER (PARTITION BY c.organization_id, c.category_code ORDER BY c.id DESC) AS rn"
        ));
        assert!(page.contains(
            "WHERE c.deleted_at IS NULL AND c.lifecycle_status = 1 AND c.tenant_id = $1"
        ));
        assert!(page.contains(
            "ON category.category_code = entry.category_code AND category.organization_id = entry.organization_id AND category.rn = 1"
        ));
        assert!(
            !page.contains("category.tenant_id IN (0, entry.tenant_id)"),
            "the page must not keep the correlated category lookup"
        );

        assert!(get.contains("entry.tenant_id = $1"));
        assert!(get.contains("entry.entry_key = $3"));
        assert!(get.contains("entry.deleted_at IS NULL"));
        assert!(get.contains("entry.lifecycle_status = 1"));
        assert!(
            get.contains("ORDER BY (entry.organization_id = $2::bigint) DESC"),
            "the organization tier is selected before the tenant-global fallback"
        );
        assert!(
            !get.contains("(entry.organization_id = 0 OR entry.organization_id = $2)"),
            "the by-key read resolves one tier deterministically"
        );
        assert!(
            get.contains("entry.published = TRUE"),
            "the by-key read must share the published gate with the list"
        );
        assert!(!get.contains("COUNT(*) OVER()"));
        assert!(normalized(&catalog_entry_get_sql()).contains(&normalized(CATALOG_ENTRY_SELECT)));
        assert!(get.contains("category.tenant_id = entry.tenant_id"));
        assert!(get.contains("category.organization_id = entry.organization_id"));

        // Both statements must carry the full entry projection: the DSH connector
        // plugin reads description, homepage, auth and prompt variables, and the
        // mount JSON comes from the batched child statement.
        for column in [
            "entry.id",
            "entry.uuid",
            "entry.tenant_id",
            "entry.organization_id",
            "entry.entry_key",
            "entry.name",
            "entry.vendor",
            "entry.category_code",
            "entry.icon_ref",
            "entry.homepage",
            "entry.summary",
            "entry.description",
            "entry.tags_json",
            "entry.auth_json",
            "entry.prompt_variables_json",
            "entry.featured",
            "entry.published",
            "entry.sort_order",
            "entry.lifecycle_status",
            "entry.version",
            "entry.created_at",
            "entry.updated_at",
            "entry.created_by",
            "entry.updated_by",
        ] {
            assert!(page.contains(column), "page projection lost {column}");
            assert!(get.contains(column), "by-key projection lost {column}");
        }
    }

    /// The server mounts and prompts of a page are two batched statements keyed
    /// by the page's entry ids; a per-row read is the N+1 shape this pins
    /// against.
    #[test]
    fn catalog_child_queries_batch_one_page_of_entry_ids() {
        for sql in [CATALOG_ENTRY_SERVERS_SQL, CATALOG_ENTRY_PROMPTS_SQL] {
            assert!(sql.contains("tenant_id = $1"));
            assert!(sql.contains("entry_id = ANY($2::bigint[])"));
            assert!(sql.contains("deleted_at IS NULL"));
            assert!(sql.contains("lifecycle_status = 1"));
            assert!(sql.contains("ORDER BY server.entry_id ASC") || sql.contains("ORDER BY prompt.entry_id ASC"));
            assert!(sql.contains("entry.organization_id = server.organization_id") || sql.contains("entry.organization_id = prompt.organization_id"));
        }
        assert!(CATALOG_ENTRY_SERVERS_SQL.contains("header_credential_bindings_json"));
        assert!(CATALOG_ENTRY_SERVERS_SQL.contains("command_ref"));
        assert!(CATALOG_ENTRY_SERVERS_SQL.contains("args_json"));
        assert!(CATALOG_ENTRY_PROMPTS_SQL.contains("\"text\""));
    }

    /// The two tool listings differ only by the `enabled` gate: the app
    /// marketplace must never offer a tool the server does not serve, while the
    /// backend-admin listing has to show the disabled rows an operator manages.
    /// Both keep the soft-deleted rows hidden and the same store ordering, and
    /// the admin variant is the exact statement the per-key `get_tool` read
    /// already serves.
    #[test]
    fn tool_listing_adds_the_enabled_gate_only_for_the_app_surface() {
        let app = normalized(&tool_list_sql(false));
        let admin = normalized(&tool_list_sql(true));

        for statement in [&app, &admin] {
            assert!(statement.contains("tenant_id = $1"));
            assert!(statement.contains("server_id = $2"));
            assert!(statement.contains("deleted_at IS NULL"));
            assert!(statement.contains("ORDER BY sort_weight ASC, created_at DESC, id DESC"));
            assert!(statement.contains(&normalized(TOOL_SELECT)));
        }

        assert_eq!(ENABLED_TOOL_FILTER, "enabled = TRUE AND lifecycle_status = 1");
        assert!(app.contains(ENABLED_TOOL_FILTER));
        assert!(
            !admin.contains(ENABLED_TOOL_FILTER),
            "the admin listing must keep disabled tools readable"
        );
    }

    /// Resources and prompts follow the same split as tools: the app listing
    /// keeps the `enabled` gate, the backend-admin listing drops it, and both
    /// keep soft-deleted rows hidden with the stable store ordering the shared
    /// pagination and `q` filter rely on.
    #[test]
    fn resource_and_prompt_listings_add_the_enabled_gate_only_for_the_app_surface() {
        for (app_sql, admin_sql, enabled_filter, order_by, select) in [
            (
                resource_list_sql(false),
                resource_list_sql(true),
                ENABLED_RESOURCE_FILTER,
                "ORDER BY created_at DESC, id DESC",
                RESOURCE_SELECT,
            ),
            (
                prompt_list_sql(false),
                prompt_list_sql(true),
                ENABLED_PROMPT_FILTER,
                "ORDER BY created_at DESC, id DESC",
                PROMPT_SELECT,
            ),
        ] {
            let app = normalized(&app_sql);
            let admin = normalized(&admin_sql);

            for statement in [&app, &admin] {
                assert!(statement.contains("tenant_id = $1"));
                assert!(statement.contains("server_id = $2"));
                assert!(statement.contains("deleted_at IS NULL"));
                assert!(statement.contains(order_by));
                assert!(statement.contains(&normalized(select)));
            }

            assert_eq!(enabled_filter, "enabled = TRUE AND lifecycle_status = 1");
            assert!(app.contains(enabled_filter));
            assert!(
                !admin.contains(enabled_filter),
                "the admin listing must keep disabled resources and prompts readable"
            );
        }
    }

    /// The snapshot fill keeps the page statement's publication gates, category
    /// label join and catalog order, and drops only the window, so the paged
    /// read and the snapshot describe the same entries.
    #[test]
    fn the_catalog_fill_statement_mirrors_the_page_statement() {
        let fill = normalized(CATALOG_ENTRY_FILL_SQL);
        let page = normalized(CATALOG_ENTRY_PAGE_SQL);
        for shared in [
            "FROM ai_mcp_catalog_entry AS entry",
            "entry.deleted_at IS NULL",
            "entry.lifecycle_status = 1",
            "entry.published = TRUE",
            "ROW_NUMBER() OVER (PARTITION BY c.organization_id, c.category_code ORDER BY c.id DESC)",
            "ORDER BY entry.sort_order ASC, entry.entry_key ASC",
        ] {
            assert!(fill.contains(shared), "the fill keeps `{shared}`");
            assert!(page.contains(shared), "the page keeps `{shared}`");
        }
        assert!(!fill.contains("LIMIT"), "the snapshot reads the whole catalog");
        assert!(
            !fill.contains(LIST_TOTAL_SQL_COLUMN),
            "the snapshot total is the entry count, not a window column"
        );
    }

    const SNAPSHOT_TENANT: u64 = 100_001;

    /// A pool whose connection is never opened: any statement it drives fails
    /// while connecting, so a read that returns rows cannot have run one.
    fn lazy_pg_pool() -> PgPool {
        sqlx::postgres::PgPoolOptions::new()
            .acquire_timeout(std::time::Duration::from_millis(500))
            .connect_lazy("postgres://sdkwork:sdkwork@127.0.0.1:1/sdkwork_mcp_catalog_snapshot")
            .expect("lazy postgres pool builds")
    }

    /// One published catalog with a tenant-global entry, an organization entry
    /// with another key and an organization override that shadows the
    /// tenant-global entry.
    fn published_snapshot() -> McpCatalogSnapshot {
        let mut alpha = catalog_entry(1, "alpha");
        alpha.sort_order = 10;
        alpha.servers = vec![catalog_server("mount-a")];
        alpha.prompts = vec![catalog_prompt("prompt-a")];
        let mut own_alpha = catalog_entry(3, "alpha");
        own_alpha.sort_order = 15;
        own_alpha.organization_id = 42;
        own_alpha.servers = vec![catalog_server("mount-own")];
        let mut beta = catalog_entry(2, "beta");
        beta.sort_order = 20;
        beta.organization_id = 42;
        McpCatalogSnapshot::new(SNAPSHOT_TENANT, vec![alpha, own_alpha, beta], 5)
    }

    fn snapshot_repository(cache: Option<McpCatalogCache>) -> crate::SqlxMcpRepository {
        let repository = crate::SqlxMcpRepository::new(lazy_pg_pool());
        match cache {
            Some(cache) => repository.with_catalog_cache(cache),
            None => repository,
        }
    }

    fn tenant_cache() -> McpCatalogCache {
        let cache: McpCatalogCache = Arc::new(CatalogCache::new("test.mcp.catalog"));
        cache.publish(5, published_snapshot());
        cache
    }

    /// An unfiltered page is one slice of the published snapshot: the statement
    /// would fail against this pool, so the rows prove it never ran. The caller's
    /// resolved organization scope is applied in memory with the same shadowed
    /// base-data fallback predicate the page statement applies.
    #[tokio::test]
    async fn an_unfiltered_page_is_served_from_the_published_snapshot() {
        use sdkwork_intelligence_mcp_service::McpRepository as _;

        let repository = snapshot_repository(Some(tenant_cache()));
        let (items, total) = repository
            .list_catalog_entries(SNAPSHOT_TENANT, 0, None, None, 20, 0)
            .await
            .expect("the snapshot answers the page");
        assert_eq!(total, 1);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].entry_key, "alpha");
        assert_eq!(items[0].organization_id, 0);
        assert_eq!(
            items[0]
                .servers
                .iter()
                .map(|mount| mount.server_key.as_str())
                .collect::<Vec<_>>(),
            ["mount-a"]
        );
        assert_eq!(
            items[0]
                .prompts
                .iter()
                .map(|prompt| prompt.prompt_key.as_str())
                .collect::<Vec<_>>(),
            ["prompt-a"]
        );

        let (own_lane, own_total) = repository
            .list_catalog_entries(SNAPSHOT_TENANT, 42, None, None, 20, 0)
            .await
            .expect("the snapshot answers the caller's organization lane");
        assert_eq!(own_total, 2);
        assert_eq!(
            own_lane
                .iter()
                .map(|entry| (entry.entry_key.as_str(), entry.organization_id))
                .collect::<Vec<_>>(),
            [("alpha", 42), ("beta", 42)]
        );
        assert_eq!(own_lane[0].servers[0].server_key, "mount-own");
        assert!(own_lane[0].prompts.is_empty());

        let past_end = repository
            .list_catalog_entries(SNAPSHOT_TENANT, 0, None, None, 20, 20)
            .await
            .expect("the snapshot answers a page past the end");
        assert_eq!(past_end.1, 1);
        assert!(past_end.0.is_empty());
    }

    /// A keyword or category request keeps reading the page statement: with no
    /// reachable database it must fail instead of answering from the snapshot.
    #[tokio::test]
    async fn a_filtered_page_always_reads_the_catalog_statement() {
        use sdkwork_intelligence_mcp_service::McpRepository as _;

        let repository = snapshot_repository(Some(tenant_cache()));
        assert!(repository
            .list_catalog_entries(SNAPSHOT_TENANT, 0, Some("alpha"), None, 20, 0)
            .await
            .is_err());
        assert!(repository
            .list_catalog_entries(SNAPSHOT_TENANT, 0, None, Some("data-retrieval"), 20, 0)
            .await
            .is_err());
    }

    /// Without a published snapshot the page falls back to the statement.
    #[tokio::test]
    async fn an_empty_cache_falls_back_to_the_page_statement() {
        use sdkwork_intelligence_mcp_service::McpRepository as _;

        let repository = snapshot_repository(None);
        assert!(repository
            .list_catalog_entries(SNAPSHOT_TENANT, 0, None, None, 20, 0)
            .await
            .is_err());
        let empty: McpCatalogCache = Arc::new(CatalogCache::new("test.mcp.catalog.empty"));
        let repository = snapshot_repository(Some(empty));
        assert!(repository
            .list_catalog_entries(SNAPSHOT_TENANT, 0, None, None, 20, 0)
            .await
            .is_err());
    }

    /// A snapshot of another tenant never answers this tenant's read.
    #[tokio::test]
    async fn a_snapshot_of_another_tenant_falls_back_to_the_page_statement() {
        use sdkwork_intelligence_mcp_service::McpRepository as _;

        let repository = snapshot_repository(Some(tenant_cache()));
        assert!(repository
            .list_catalog_entries(SNAPSHOT_TENANT + 1, 0, None, None, 20, 0)
            .await
            .is_err());
        assert!(repository
            .catalog_snapshot(SNAPSHOT_TENANT + 1)
            .await
            .expect("snapshot read")
            .is_none());
        let snapshot = repository
            .catalog_snapshot(SNAPSHOT_TENANT)
            .await
            .expect("snapshot read")
            .expect("the tenant snapshot is published");
        assert_eq!(snapshot.generation, 5);
        assert_eq!(snapshot.entries.len(), 3);
    }

    /// The remaining read-only published-catalog-entry fallback is a machine
    /// declaration: the allowlisted base-data domain and its read-only contract
    /// must stay in place, and the widened SQL source must be named by the
    /// declaration. Categories are exact-scope resources and are not declared.
    #[test]
    fn tenant_global_catalog_fallback_declaration_is_allowlisted() {
        let declaration = include_str!("../../../specs/organization-global-fallback.json");
        assert!(declaration.contains("\"kind\": \"sdkwork.organization-global-fallback\""));
        assert_eq!(declaration.matches("\"domain\": \"base-data\"").count(), 1);
        assert_eq!(declaration.matches("\"readOnly\": true").count(), 1);
        assert!(!declaration.contains("\"readOnly\": false"));
        assert!(declaration.contains("list_public_servers_page"));
        assert!(declaration.contains("list_public_categories_page"));
        assert!(declaration.contains("list_public_featured_shelves"));
        assert!(declaration.contains("catalog.entries.list"));
        assert!(declaration.contains("catalog.entries.retrieve"));
        assert!(declaration.contains("mcp.getCatalogSnapshot"));
        assert!(declaration.contains("ai_mcp_featured_shelf"));
        assert!(declaration.contains("ai_mcp_server_category"));
        assert!(declaration.contains("shadows"));
        assert!(declaration.contains("tenant-global organization_id = 0 published entries"));
        assert!(declaration.contains("selected first by the single-key lookup"));
        assert!(declaration.contains("snapshot ETag binds the verified tenant"));
        assert!(!declaration.contains("return the caller's organization_id catalog entries together with"));
        assert!(!declaration.contains("categories.create"));
        assert!(!declaration.contains("servers.update"));
        for sql in [CATEGORY_PAGE_SQL, CATALOG_CATEGORY_PAGE_SQL] {
            assert!(sql.contains("tenant_id = $1"));
            assert!(!sql.contains("organization_id IN (0"));
            assert!(!sql.contains("tenant_id IN (0"));
        }
        assert!(CATALOG_ENTRY_SELECT.contains("category.organization_id = entry.organization_id"));
        assert!(CATALOG_ENTRY_PAGE_SQL.contains("category.organization_id = entry.organization_id"));
        assert!(CATALOG_ENTRY_FILL_SQL.contains("category.organization_id = entry.organization_id"));
        assert!(CATALOG_ENTRY_PAGE_SQL.contains("NOT EXISTS"));
        assert!(CATALOG_ENTRY_PAGE_SQL.contains("$2::bigint <> 0"));
        assert!(!CATALOG_ENTRY_PAGE_SQL.contains("c.tenant_id IN (0"));
        assert!(!CATALOG_ENTRY_FILL_SQL.contains("c.tenant_id IN (0"));
        assert!(!CATALOG_ENTRY_PAGE_SQL.contains("(entry.organization_id = 0 OR entry.organization_id = $2)"));
        assert!(!catalog_entry_get_sql().contains("(entry.organization_id = 0 OR entry.organization_id = $2)"));
        assert!(declaration.contains(
            "crates/sdkwork-intelligence-mcp-repository-sqlx/src/postgres.rs"
        ));
        for sql in [FEATURED_SHELF_ADMIN_SQL, FEATURED_SHELF_MEMBER_SQL] {
            assert!(sql.contains("organization_id = $3"));
            assert!(!sql.contains("organization_id IN (0, $3)"));
        }
    }
}
