use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;

use sdkwork_intelligence_mcp_repository_sqlx::SqlxMcpRepository;
use sdkwork_intelligence_mcp_service::{
    McpCategoryMoveDirection, McpCategoryUpdate, McpRepository, McpService, McpServiceError,
};
use sdkwork_mcp_contract::{
    McpAuthKind, McpConnectorRecord, McpLifecycleStatus, McpPromptRecord, McpPublishStatus,
    McpResourceRecord, McpToolRecord, McpTransportKind,
};
use sdkwork_utils_rust::CatalogViewQuery;

mod support;

const BASELINE: &str =
    include_str!("../../../database/ddl/baseline/postgres/0001_mcp_baseline.sql");
const TENANT: u64 = 100_001;

async fn connect(url: &str) -> PgPool {
    PgPoolOptions::new()
        // One connection keeps the session-scoped `search_path` on every query.
        .max_connections(1)
        .connect(url)
        .await
        .expect("connect MCP PostgreSQL test database")
}

async fn insert_server(pool: &PgPool, id: i64, key: &str, created_at: &str, updated_at: &str) {
    sqlx::query(
        "INSERT INTO ai_mcp_server \
         (id, uuid, tenant_id, organization_id, server_key, name, created_at, updated_at) \
         VALUES ($1, $2, $3, 0, $4, $4, $5::timestamptz, $6::timestamptz)",
    )
    .bind(id)
    .bind(format!("uuid-server-{id}"))
    .bind(TENANT as i64)
    .bind(key)
    .bind(created_at)
    .bind(updated_at)
    .execute(pool)
    .await
    .expect("insert admin-list test server");
}

async fn insert_category(pool: &PgPool, id: i64, code: &str, sort_order: i32, created_at: &str) {
    sqlx::query(
        "INSERT INTO ai_mcp_server_category \
         (id, uuid, tenant_id, organization_id, category_code, name, sort_order, created_at, updated_at) \
         VALUES ($1, $2, $3, 0, $4, $4, $5, $6::timestamptz, $6::timestamptz)",
    )
    .bind(id)
    .bind(format!("uuid-category-{id}"))
    .bind(TENANT as i64)
    .bind(code)
    .bind(sort_order)
    .bind(created_at)
    .execute(pool)
    .await
    .expect("insert admin-list test category");
}

async fn insert_connector(
    pool: &PgPool,
    id: i64,
    server_id: i64,
    key: &str,
    created_at: &str,
    updated_at: &str,
) {
    sqlx::query(
        "INSERT INTO ai_mcp_connector \
         (id, uuid, tenant_id, organization_id, server_id, connector_key, transport, \
          lifecycle_status, created_at, updated_at) \
         VALUES ($1, $2, $3, 0, $4, $5, 'stdio', 1, $6::timestamptz, $7::timestamptz)",
    )
    .bind(id)
    .bind(format!("uuid-connector-{id}"))
    .bind(TENANT as i64)
    .bind(server_id)
    .bind(key)
    .bind(created_at)
    .bind(updated_at)
    .execute(pool)
    .await
    .expect("insert admin-list test connector");
}

async fn insert_tool(
    pool: &PgPool,
    id: i64,
    server_id: i64,
    key: &str,
    sort_weight: i32,
    created_at: &str,
) {
    sqlx::query(
        "INSERT INTO ai_mcp_tool \
         (id, uuid, tenant_id, organization_id, server_id, connector_id, tool_key, name, \
          enabled, sort_weight, created_at, updated_at) \
         VALUES ($1, $2, $3, 0, $4, 1, $5, $5, $6, $7, $8::timestamptz, $8::timestamptz)",
    )
    .bind(id)
    .bind(format!("uuid-tool-{id}"))
    .bind(TENANT as i64)
    .bind(server_id)
    .bind(key)
    .bind(sort_weight != 0 || id != 402)
    .bind(sort_weight)
    .bind(created_at)
    .execute(pool)
    .await
    .expect("insert admin-list test tool");
}

async fn insert_resource(pool: &PgPool, id: i64, server_id: i64, key: &str, created_at: &str) {
    sqlx::query(
        "INSERT INTO ai_mcp_resource \
         (id, uuid, tenant_id, organization_id, server_id, connector_id, resource_key, uri, name, \
          created_at, updated_at) \
         VALUES ($1, $2, $3, 0, $4, 1, $5, $6, $5, $7::timestamptz, $7::timestamptz)",
    )
    .bind(id)
    .bind(format!("uuid-resource-{id}"))
    .bind(TENANT as i64)
    .bind(server_id)
    .bind(key)
    .bind(format!("file:///test/{key}"))
    .bind(created_at)
    .execute(pool)
    .await
    .expect("insert admin-list test resource");
}

async fn insert_prompt(pool: &PgPool, id: i64, server_id: i64, key: &str, created_at: &str) {
    sqlx::query(
        "INSERT INTO ai_mcp_prompt \
         (id, uuid, tenant_id, organization_id, server_id, connector_id, prompt_key, name, \
          created_at, updated_at) \
         VALUES ($1, $2, $3, 0, $4, 1, $5, $5, $6::timestamptz, $6::timestamptz)",
    )
    .bind(id)
    .bind(format!("uuid-prompt-{id}"))
    .bind(TENANT as i64)
    .bind(server_id)
    .bind(key)
    .bind(created_at)
    .execute(pool)
    .await
    .expect("insert admin-list test prompt");
}

async fn insert_server_in_org(
    pool: &PgPool,
    id: i64,
    organization_id: i64,
    key: &str,
    created_at: &str,
    updated_at: &str,
) {
    sqlx::query(
        "INSERT INTO ai_mcp_server \
         (id, uuid, tenant_id, organization_id, server_key, name, created_at, updated_at) \
         VALUES ($1, $2, $3, $4, $5, $5, $6::timestamptz, $7::timestamptz)",
    )
    .bind(id)
    .bind(format!("uuid-server-{id}"))
    .bind(TENANT as i64)
    .bind(organization_id)
    .bind(key)
    .bind(created_at)
    .bind(updated_at)
    .execute(pool)
    .await
    .expect("insert organization-scoped test server");
}

async fn insert_connector_in_org(
    pool: &PgPool,
    id: i64,
    organization_id: i64,
    server_id: i64,
    key: &str,
) {
    sqlx::query(
        "INSERT INTO ai_mcp_connector \
         (id, uuid, tenant_id, organization_id, server_id, connector_key, transport, \
          lifecycle_status, created_at, updated_at) \
         VALUES ($1, $2, $3, $4, $5, $6, 'stdio', 1, '2026-01-01', '2026-01-01')",
    )
    .bind(id)
    .bind(format!("uuid-connector-{id}"))
    .bind(TENANT as i64)
    .bind(organization_id)
    .bind(server_id)
    .bind(key)
    .execute(pool)
    .await
    .expect("insert organization-scoped test connector");
}

async fn insert_tool_in_org(
    pool: &PgPool,
    id: i64,
    organization_id: i64,
    server_id: i64,
    connector_id: i64,
    key: &str,
    name: &str,
) {
    sqlx::query(
        "INSERT INTO ai_mcp_tool \
         (id, uuid, tenant_id, organization_id, server_id, connector_id, tool_key, name, \
          enabled, sort_weight, created_at, updated_at) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, TRUE, 0, '2026-01-01', '2026-01-01')",
    )
    .bind(id)
    .bind(format!("uuid-tool-{id}"))
    .bind(TENANT as i64)
    .bind(organization_id)
    .bind(server_id)
    .bind(connector_id)
    .bind(key)
    .bind(name)
    .execute(pool)
    .await
    .expect("insert organization-scoped test tool");
}

async fn insert_resource_in_org(
    pool: &PgPool,
    id: i64,
    organization_id: i64,
    server_id: i64,
    connector_id: i64,
    key: &str,
    uri: &str,
) {
    sqlx::query(
        "INSERT INTO ai_mcp_resource \
         (id, uuid, tenant_id, organization_id, server_id, connector_id, resource_key, uri, name, \
          created_at, updated_at) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $7, '2026-01-01', '2026-01-01')",
    )
    .bind(id)
    .bind(format!("uuid-resource-{id}"))
    .bind(TENANT as i64)
    .bind(organization_id)
    .bind(server_id)
    .bind(connector_id)
    .bind(key)
    .bind(uri)
    .execute(pool)
    .await
    .expect("insert organization-scoped test resource");
}

async fn insert_prompt_in_org(
    pool: &PgPool,
    id: i64,
    organization_id: i64,
    server_id: i64,
    connector_id: i64,
    key: &str,
    name: &str,
) {
    sqlx::query(
        "INSERT INTO ai_mcp_prompt \
         (id, uuid, tenant_id, organization_id, server_id, connector_id, prompt_key, name, \
          created_at, updated_at) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, '2026-01-01', '2026-01-01')",
    )
    .bind(id)
    .bind(format!("uuid-prompt-{id}"))
    .bind(TENANT as i64)
    .bind(organization_id)
    .bind(server_id)
    .bind(connector_id)
    .bind(key)
    .bind(name)
    .execute(pool)
    .await
    .expect("insert organization-scoped test prompt");
}

async fn insert_invocation_in_org(
    pool: &PgPool,
    id: i64,
    organization_id: i64,
    server_id: i64,
    target_key: &str,
) {
    sqlx::query(
        "INSERT INTO ai_mcp_invocation_log \
         (id, uuid, tenant_id, organization_id, server_id, invocation_kind, target_key, \
          invoked_at, created_at) \
         VALUES ($1, $2, $3, $4, $5, 'tool', $6, '2026-01-01', '2026-01-01')",
    )
    .bind(id)
    .bind(format!("uuid-invocation-{id}"))
    .bind(TENANT as i64)
    .bind(organization_id)
    .bind(server_id)
    .bind(target_key)
    .execute(pool)
    .await
    .expect("insert organization-scoped test invocation");
}

async fn insert_invocation(
    pool: &PgPool,
    id: i64,
    server_id: i64,
    target_key: &str,
    invoked_at: &str,
    created_at: &str,
) {
    sqlx::query(
        "INSERT INTO ai_mcp_invocation_log \
         (id, uuid, tenant_id, organization_id, server_id, invocation_kind, target_key, \
          invoked_at, created_at) \
         VALUES ($1, $2, $3, 0, $4, 'tool', $5, $6::timestamptz, $7::timestamptz)",
    )
    .bind(id)
    .bind(format!("uuid-invocation-{id}"))
    .bind(TENANT as i64)
    .bind(server_id)
    .bind(target_key)
    .bind(invoked_at)
    .bind(created_at)
    .execute(pool)
    .await
    .expect("insert admin-list test invocation");
}

async fn insert_shelf(pool: &PgPool, id: i64, shelf_code: &str, sort_order: i32, created_at: &str) {
    sqlx::query(
        "INSERT INTO ai_mcp_featured_shelf \
         (id, uuid, tenant_id, organization_id, shelf_code, scope, kind, title, sort_order, \
          lifecycle_status, created_at, updated_at) \
         VALUES ($1, $2, $3, 0, $4, 'mcp', 'collection', $4, $5, 1, \
                 $6::timestamptz, $6::timestamptz)",
    )
    .bind(id)
    .bind(format!("uuid-shelf-{id}"))
    .bind(TENANT as i64)
    .bind(shelf_code)
    .bind(sort_order)
    .bind(created_at)
    .execute(pool)
    .await
    .expect("insert admin-list test shelf");
}

async fn insert_shelf_member(
    pool: &PgPool,
    id: i64,
    shelf_id: i64,
    item_key: &str,
    sort_order: i32,
    created_at: &str,
) {
    sqlx::query(
        "INSERT INTO ai_mcp_featured_shelf_item \
         (id, uuid, tenant_id, featured_id, item_key, sort_order, lifecycle_status, \
          created_at, updated_at) \
         VALUES ($1, $2, $3, $4, $5, $6, 1, $7::timestamptz, $7::timestamptz)",
    )
    .bind(id)
    .bind(format!("uuid-shelf-item-{id}"))
    .bind(TENANT as i64)
    .bind(shelf_id)
    .bind(item_key)
    .bind(sort_order)
    .bind(created_at)
    .execute(pool)
    .await
    .expect("insert admin-list test shelf member");
}

/// Backend-admin lists must not expose the old name/id/updated_at order. With
/// no configured sort they serve the newest row first (`created_at DESC, id
/// DESC`). A configured `sort_order`/`sort_weight` remains the leading key, and
/// ties in that key also fall back to newest first. The invocation list is
/// newest-first by its invocation timestamp.
#[tokio::test]
async fn admin_lists_default_to_newest_first_and_keep_configured_sort_first() {
    let Some(url) = support::live_test_postgres_url("SDKWORK_MCP_POSTGRES_URL") else {
        return;
    };
    let admin = connect(&url).await;
    let schema = format!(
        "mcp_admin_order_check_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    );
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA \"{schema}\"")))
        .execute(&admin)
        .await
        .expect("create MCP admin order schema");

    let pool = connect(&url).await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "SET search_path TO \"{schema}\""
    )))
    .execute(&pool)
    .await
    .expect("set MCP admin order search path");
    sqlx::raw_sql(BASELINE)
        .execute(&pool)
        .await
        .expect("apply MCP baseline");

    // Servers: a newer `updated_at` must no longer outrank a newer `created_at`.
    insert_server(&pool, 104, "server-oldest", "2026-01-01", "2031-01-01").await;
    insert_server(&pool, 102, "server-tie-low", "2026-01-02", "2030-01-01").await;
    insert_server(&pool, 103, "server-tie-high", "2026-01-02", "2030-01-01").await;
    insert_server(&pool, 101, "server-newest", "2026-01-03", "2020-01-01").await;

    // Categories: `sort_order` wins; the default zero group falls back to newest.
    insert_category(&pool, 204, "cat-configured-first", -5, "2020-01-01").await;
    insert_category(&pool, 202, "cat-tie-low", 0, "2026-01-02").await;
    insert_category(&pool, 203, "cat-tie-high", 0, "2026-01-02").await;
    insert_category(&pool, 201, "cat-newest", 0, "2026-01-03").await;

    // Connectors.
    insert_connector(
        &pool,
        304,
        101,
        "connector-oldest",
        "2026-01-01",
        "2031-01-01",
    )
    .await;
    insert_connector(
        &pool,
        302,
        101,
        "connector-tie-low",
        "2026-01-02",
        "2030-01-01",
    )
    .await;
    insert_connector(
        &pool,
        303,
        101,
        "connector-tie-high",
        "2026-01-02",
        "2030-01-01",
    )
    .await;
    insert_connector(
        &pool,
        301,
        101,
        "connector-newest",
        "2026-01-03",
        "2020-01-01",
    )
    .await;

    // Tools: `sort_weight` wins; the default zero group falls back to newest.
    insert_tool(&pool, 404, 101, "tool-configured-first", -10, "2020-01-01").await;
    insert_tool(&pool, 402, 101, "tool-tie-low", 0, "2026-01-02").await;
    insert_tool(&pool, 403, 101, "tool-tie-high", 0, "2026-01-02").await;
    insert_tool(&pool, 401, 101, "tool-newest", 0, "2026-01-03").await;

    insert_resource(&pool, 502, 101, "resource-tie-low", "2026-01-02").await;
    insert_resource(&pool, 503, 101, "resource-tie-high", "2026-01-02").await;
    insert_resource(&pool, 501, 101, "resource-newest", "2026-01-03").await;

    insert_prompt(&pool, 602, 101, "prompt-tie-low", "2026-01-02").await;
    insert_prompt(&pool, 603, 101, "prompt-tie-high", "2026-01-02").await;
    insert_prompt(&pool, 601, 101, "prompt-newest", "2026-01-03").await;

    // Invocations already ordered by `invoked_at DESC, id DESC`; a later
    // `created_at` must not let an older invocation jump the queue.
    insert_invocation(
        &pool,
        704,
        101,
        "invocation-oldest",
        "2026-01-01",
        "2030-01-01",
    )
    .await;
    insert_invocation(
        &pool,
        702,
        101,
        "invocation-tie-low",
        "2026-01-02",
        "2020-01-01",
    )
    .await;
    insert_invocation(
        &pool,
        703,
        101,
        "invocation-tie-high",
        "2026-01-02",
        "2020-01-01",
    )
    .await;
    insert_invocation(
        &pool,
        701,
        101,
        "invocation-newest",
        "2026-01-03",
        "2020-01-01",
    )
    .await;

    // Shelves and their members: configured sort first, newest tie-breaker.
    insert_shelf(&pool, 804, "shelf-configured-first", -10, "2020-01-01").await;
    insert_shelf(&pool, 802, "shelf-tie-low", 0, "2026-01-02").await;
    insert_shelf(&pool, 803, "shelf-tie-high", 0, "2026-01-02").await;
    insert_shelf(&pool, 801, "shelf-newest", 0, "2026-01-03").await;
    insert_shelf_member(
        &pool,
        814,
        801,
        "member-configured-first",
        -10,
        "2020-01-01",
    )
    .await;
    insert_shelf_member(&pool, 812, 801, "member-tie-low", 0, "2026-01-02").await;
    insert_shelf_member(&pool, 813, 801, "member-tie-high", 0, "2026-01-02").await;
    insert_shelf_member(&pool, 811, 801, "member-newest", 0, "2026-01-03").await;

    let repository = SqlxMcpRepository::new(pool.clone());
    let filter = CatalogViewQuery {
        category_code: None,
        role_codes: None,
    }
    .to_filter();

    let expected_servers = [
        "server-newest",
        "server-tie-high",
        "server-tie-low",
        "server-oldest",
    ];
    let (servers, total) = repository
        .list_servers_page(TENANT, 0, &filter, None, None, 20, 0)
        .await
        .expect("admin server page");
    assert_eq!(total, 4);
    assert_eq!(
        servers
            .iter()
            .map(|server| server.server_key.as_str())
            .collect::<Vec<_>>(),
        expected_servers
    );
    let (first_page, first_total) = repository
        .list_servers_page(TENANT, 0, &filter, None, None, 2, 0)
        .await
        .expect("first ordered server page");
    let (second_page, second_total) = repository
        .list_servers_page(TENANT, 0, &filter, None, None, 2, 2)
        .await
        .expect("second ordered server page");
    assert_eq!(first_total, 4);
    assert_eq!(second_total, 4);
    assert_eq!(
        first_page
            .iter()
            .chain(second_page.iter())
            .map(|server| server.server_key.as_str())
            .collect::<Vec<_>>(),
        expected_servers,
        "offset pages must continue the newest-first order without gaps"
    );
    let unpaged_servers = repository
        .list_servers(TENANT, 0)
        .await
        .expect("unpaged admin server list");
    assert_eq!(
        unpaged_servers
            .iter()
            .map(|server| server.server_key.as_str())
            .collect::<Vec<_>>(),
        expected_servers
    );

    let expected_categories = [
        "cat-configured-first",
        "cat-newest",
        "cat-tie-high",
        "cat-tie-low",
    ];
    let (categories, total) = repository
        .list_categories_page(TENANT, 0, &filter, None, None, 20, 0)
        .await
        .expect("admin category page");
    assert_eq!(total, 4);
    assert_eq!(
        categories
            .iter()
            .map(|category| category.category_code.as_str())
            .collect::<Vec<_>>(),
        expected_categories
    );
    let unpaged_categories = repository
        .list_categories(TENANT, 0)
        .await
        .expect("unpaged admin category list");
    assert_eq!(
        unpaged_categories
            .iter()
            .map(|category| category.category_code.as_str())
            .collect::<Vec<_>>(),
        expected_categories
    );

    let expected_connectors = [
        "connector-newest",
        "connector-tie-high",
        "connector-tie-low",
        "connector-oldest",
    ];
    let (connectors, total) = repository
        .list_connectors_page(TENANT, 0, 101, None, 20, 0)
        .await
        .expect("admin connector page");
    assert_eq!(total, 4);
    assert_eq!(
        connectors
            .iter()
            .map(|connector| connector.connector_key.as_str())
            .collect::<Vec<_>>(),
        expected_connectors
    );
    let unpaged_connectors = repository
        .list_connectors(TENANT, 0, 101)
        .await
        .expect("unpaged admin connector list");
    assert_eq!(
        unpaged_connectors
            .iter()
            .map(|connector| connector.connector_key.as_str())
            .collect::<Vec<_>>(),
        expected_connectors
    );

    let tools = repository
        .list_tools(TENANT, 0, 101, true)
        .await
        .expect("admin tool list");
    assert_eq!(tools.len(), 4);
    assert_eq!(
        tools
            .iter()
            .map(|tool| tool.tool_key.as_str())
            .collect::<Vec<_>>(),
        [
            "tool-configured-first",
            "tool-newest",
            "tool-tie-high",
            "tool-tie-low"
        ]
    );

    let resources = repository
        .list_resources(TENANT, 0, 101, true)
        .await
        .expect("admin resource list");
    assert_eq!(
        resources
            .iter()
            .map(|resource| resource.resource_key.as_str())
            .collect::<Vec<_>>(),
        ["resource-newest", "resource-tie-high", "resource-tie-low"]
    );

    let prompts = repository
        .list_prompts(TENANT, 0, 101, true)
        .await
        .expect("admin prompt list");
    assert_eq!(
        prompts
            .iter()
            .map(|prompt| prompt.prompt_key.as_str())
            .collect::<Vec<_>>(),
        ["prompt-newest", "prompt-tie-high", "prompt-tie-low"]
    );

    let (invocations, total) = repository
        .list_invocations(TENANT, 0, None, None, None, 20, 0)
        .await
        .expect("admin invocation page");
    assert_eq!(total, 4);
    assert_eq!(
        invocations
            .iter()
            .map(|invocation| invocation.target_key.as_str())
            .collect::<Vec<_>>(),
        [
            "invocation-newest",
            "invocation-tie-high",
            "invocation-tie-low",
            "invocation-oldest"
        ]
    );

    let shelves = repository
        .list_featured_shelves_admin(TENANT, 0, "mcp")
        .await
        .expect("admin featured shelf list");
    assert_eq!(
        shelves
            .iter()
            .map(|shelf| shelf.shelf.shelf_code.as_str())
            .collect::<Vec<_>>(),
        [
            "shelf-configured-first",
            "shelf-newest",
            "shelf-tie-high",
            "shelf-tie-low"
        ]
    );
    let shelf = shelves
        .iter()
        .find(|shelf| shelf.shelf.shelf_code == "shelf-newest")
        .expect("the newest shelf is listed");
    assert_eq!(
        shelf
            .shelf
            .items
            .iter()
            .map(|item| item.item_key.as_str())
            .collect::<Vec<_>>(),
        [
            "member-configured-first",
            "member-newest",
            "member-tie-high",
            "member-tie-low"
        ]
    );

    pool.close().await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP SCHEMA \"{schema}\" CASCADE"
    )))
    .execute(&admin)
    .await
    .expect("drop MCP admin order schema");
    admin.close().await;
}

#[tokio::test]
async fn connector_conflict_cannot_overwrite_another_organizations_row() {
    let Some(url) = support::live_test_postgres_url("SDKWORK_MCP_POSTGRES_URL") else {
        return;
    };
    let admin = connect(&url).await;
    let schema = format!(
        "mcp_connector_org_scope_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    );
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA \"{schema}\"")))
        .execute(&admin)
        .await
        .expect("create MCP connector scope schema");
    let pool = connect(&url).await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "SET search_path TO \"{schema}\""
    )))
    .execute(&pool)
    .await
    .expect("set MCP connector scope search path");
    sqlx::raw_sql(BASELINE)
        .execute(&pool)
        .await
        .expect("apply MCP baseline");
    insert_server(
        &pool,
        101,
        "connector-scope-server",
        "2026-01-01",
        "2026-01-01",
    )
    .await;
    insert_connector(
        &pool,
        401,
        101,
        "shared-conflict-key",
        "2026-01-01",
        "2026-01-01",
    )
    .await;
    sqlx::query(
        "UPDATE ai_mcp_connector SET endpoint_url = 'https://org-zero.invalid/original' WHERE id = 401",
    )
    .execute(&pool)
    .await
    .expect("mark owning connector endpoint");

    let repository = SqlxMcpRepository::new(pool.clone());
    let incoming = McpConnectorRecord {
        id: 9901,
        uuid: "uuid-foreign-connector".to_string(),
        tenant_id: TENANT,
        organization_id: 42,
        server_id: 101,
        connector_key: "shared-conflict-key".to_string(),
        publish_status: McpPublishStatus::Draft,
        transport: McpTransportKind::Http,
        endpoint_url: Some("https://org-42.invalid/replaced".to_string()),
        command_ref: None,
        args_json: "[]".to_string(),
        env_schema_json: "{}".to_string(),
        auth_type: McpAuthKind::None,
        secret_ref: None,
        timeout_ms: 30_000,
        retry_policy_json: "{}".to_string(),
        config_hash: None,
        lifecycle_status: McpLifecycleStatus::Draft,
        version: 7,
        created_at: "2026-01-01T00:00:00Z".to_string(),
        updated_at: "2026-01-01T00:00:00Z".to_string(),
        created_by: 42,
        updated_by: 42,
        deleted_at: None,
    };
    let error = repository
        .upsert_connector(incoming)
        .await
        .expect_err("foreign organization conflict must not update the row");
    assert!(matches!(error, McpServiceError::NotFound(_)));
    let original = repository
        .get_connector(TENANT, 0, 101, "shared-conflict-key")
        .await
        .expect("original connector remains");
    assert_eq!(original.organization_id, 0);
    assert_eq!(
        original.endpoint_url.as_deref(),
        Some("https://org-zero.invalid/original")
    );
    assert_eq!(original.version, 0);

    pool.close().await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP SCHEMA \"{schema}\" CASCADE"
    )))
    .execute(&admin)
    .await
    .expect("drop MCP connector scope schema");
    admin.close().await;
}

#[tokio::test]
async fn tool_conflict_cannot_overwrite_another_organizations_row() {
    let Some(url) = support::live_test_postgres_url("SDKWORK_MCP_POSTGRES_URL") else {
        return;
    };
    let admin = connect(&url).await;
    let schema = format!(
        "mcp_tool_org_scope_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    );
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA \"{schema}\"")))
        .execute(&admin)
        .await
        .expect("create MCP tool scope schema");
    let pool = connect(&url).await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "SET search_path TO \"{schema}\""
    )))
    .execute(&pool)
    .await
    .expect("set MCP tool scope search path");
    sqlx::raw_sql(BASELINE)
        .execute(&pool)
        .await
        .expect("apply MCP baseline");
    insert_server(&pool, 102, "tool-scope-server", "2026-01-01", "2026-01-01").await;
    insert_tool(&pool, 403, 102, "shared-tool-key", 0, "2026-01-01").await;

    let repository = SqlxMcpRepository::new(pool.clone());
    let incoming = McpToolRecord {
        id: 9902,
        uuid: "uuid-foreign-tool".to_string(),
        tenant_id: TENANT,
        organization_id: 42,
        server_id: 102,
        connector_id: 1,
        tool_key: "shared-tool-key".to_string(),
        name: "Foreign replacement".to_string(),
        description: Some("must not overwrite".to_string()),
        input_schema_json: "{}".to_string(),
        output_schema_json: "{}".to_string(),
        risk_level: "low".to_string(),
        requires_approval: false,
        enabled: true,
        lifecycle_status: McpLifecycleStatus::Draft,
        rate_limit_policy_json: "{}".to_string(),
        schema_hash: None,
        discovered_at: None,
        last_invoked_at: None,
        sort_weight: 0,
        version: 7,
        created_at: "2026-01-01T00:00:00Z".to_string(),
        updated_at: "2026-01-01T00:00:00Z".to_string(),
        created_by: 42,
        updated_by: 42,
        deleted_at: None,
    };
    let error = repository
        .upsert_tool(incoming)
        .await
        .expect_err("foreign organization conflict must not update the tool");
    assert!(matches!(error, McpServiceError::NotFound(_)));
    let original = repository
        .get_tool(TENANT, 0, 102, "shared-tool-key")
        .await
        .expect("original tool remains");
    assert_eq!(original.organization_id, 0);
    assert_eq!(original.name, "shared-tool-key");
    assert_eq!(original.version, 0);

    pool.close().await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP SCHEMA \"{schema}\" CASCADE"
    )))
    .execute(&admin)
    .await
    .expect("drop MCP tool scope schema");
    admin.close().await;
}

#[tokio::test]
async fn resource_and_prompt_conflicts_cannot_overwrite_another_organizations_rows() {
    let Some(url) = support::live_test_postgres_url("SDKWORK_MCP_POSTGRES_URL") else {
        return;
    };
    let admin = connect(&url).await;
    let schema = format!(
        "mcp_children_org_scope_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    );
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA \"{schema}\"")))
        .execute(&admin)
        .await
        .expect("create MCP children scope schema");
    let pool = connect(&url).await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "SET search_path TO \"{schema}\""
    )))
    .execute(&pool)
    .await
    .expect("set MCP children scope search path");
    sqlx::raw_sql(BASELINE)
        .execute(&pool)
        .await
        .expect("apply MCP baseline");
    insert_server(
        &pool,
        103,
        "children-scope-server",
        "2026-01-01",
        "2026-01-01",
    )
    .await;
    insert_resource(&pool, 404, 103, "shared-resource-key", "2026-01-01").await;
    insert_prompt(&pool, 405, 103, "shared-prompt-key", "2026-01-01").await;
    sqlx::query(
        "UPDATE ai_mcp_resource SET uri = 'https://org-zero.invalid/resource' WHERE id = 404",
    )
    .execute(&pool)
    .await
    .expect("mark owning resource uri");
    sqlx::query("UPDATE ai_mcp_prompt SET name = 'org-zero-prompt' WHERE id = 405")
        .execute(&pool)
        .await
        .expect("mark owning prompt name");

    let repository = SqlxMcpRepository::new(pool.clone());
    let incoming_resource = McpResourceRecord {
        id: 9903,
        uuid: "uuid-foreign-resource".to_string(),
        tenant_id: TENANT,
        organization_id: 42,
        server_id: 103,
        connector_id: 1,
        resource_key: "shared-resource-key".to_string(),
        uri: "https://org-42.invalid/resource".to_string(),
        name: "Foreign replacement".to_string(),
        description: Some("must not overwrite".to_string()),
        mime_type: Some("text/plain".to_string()),
        enabled: true,
        lifecycle_status: McpLifecycleStatus::Draft,
        discovered_at: None,
        version: 7,
        created_at: "2026-01-01T00:00:00Z".to_string(),
        updated_at: "2026-01-01T00:00:00Z".to_string(),
        created_by: 42,
        updated_by: 42,
        deleted_at: None,
    };
    assert!(matches!(
        repository.upsert_resource(incoming_resource).await,
        Err(McpServiceError::NotFound(_))
    ));
    let original_resource = repository
        .get_resource(TENANT, 0, 103, "shared-resource-key")
        .await
        .expect("original resource remains");
    assert_eq!(original_resource.organization_id, 0);
    assert_eq!(original_resource.uri, "https://org-zero.invalid/resource");
    assert_eq!(original_resource.version, 0);

    let incoming_prompt = McpPromptRecord {
        id: 9904,
        uuid: "uuid-foreign-prompt".to_string(),
        tenant_id: TENANT,
        organization_id: 42,
        server_id: 103,
        connector_id: 1,
        prompt_key: "shared-prompt-key".to_string(),
        name: "Foreign replacement".to_string(),
        description: Some("must not overwrite".to_string()),
        arguments_schema_json: "{}".to_string(),
        enabled: true,
        lifecycle_status: McpLifecycleStatus::Draft,
        discovered_at: None,
        version: 7,
        created_at: "2026-01-01T00:00:00Z".to_string(),
        updated_at: "2026-01-01T00:00:00Z".to_string(),
        created_by: 42,
        updated_by: 42,
        deleted_at: None,
    };
    assert!(matches!(
        repository.upsert_prompt(incoming_prompt).await,
        Err(McpServiceError::NotFound(_))
    ));
    let original_prompt = repository
        .get_prompt(TENANT, 0, 103, "shared-prompt-key")
        .await
        .expect("original prompt remains");
    assert_eq!(original_prompt.organization_id, 0);
    assert_eq!(original_prompt.name, "org-zero-prompt");
    assert_eq!(original_prompt.version, 0);

    pool.close().await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP SCHEMA \"{schema}\" CASCADE"
    )))
    .execute(&admin)
    .await
    .expect("drop MCP children scope schema");
    admin.close().await;
}

#[tokio::test]
async fn server_visibility_grants_are_replaced_with_the_same_organization_transaction() {
    let Some(url) = support::live_test_postgres_url("SDKWORK_MCP_POSTGRES_URL") else {
        return;
    };
    let admin = connect(&url).await;
    let schema = format!(
        "mcp_grant_scope_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    );
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA \"{schema}\"")))
        .execute(&admin)
        .await
        .expect("create MCP grant scope schema");
    let pool = connect(&url).await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "SET search_path TO \"{schema}\""
    )))
    .execute(&pool)
    .await
    .expect("set MCP grant scope search path");
    sqlx::raw_sql(BASELINE)
        .execute(&pool)
        .await
        .expect("apply MCP baseline");
    insert_server(&pool, 104, "grant-scope-server", "2026-01-01", "2026-01-01").await;
    sqlx::query(
        "INSERT INTO ai_mcp_visibility_grant (tenant_id, resource_id, role_code) VALUES ($1, 104, 'stale_role')",
    )
    .bind(TENANT as i64)
    .execute(&pool)
    .await
    .expect("seed stale visibility grant");

    let repository = SqlxMcpRepository::new(pool.clone());
    let mut server = repository
        .get_server(TENANT, 0, "grant-scope-server")
        .await
        .expect("read owning server");
    server.allowed_role_codes = vec!["org_finance".to_string(), "org_admin".to_string()];
    let saved = repository
        .upsert_server(server.clone())
        .await
        .expect("upsert owning server with new grants");
    assert_eq!(saved.allowed_role_codes, vec!["org_admin", "org_finance"]);
    let role_restricted: bool =
        sqlx::query_scalar("SELECT role_restricted FROM ai_mcp_server WHERE id = 104")
            .fetch_one(&pool)
            .await
            .expect("read server role_restricted");
    assert!(role_restricted);
    let roles: Vec<String> = sqlx::query_scalar(
        "SELECT role_code FROM ai_mcp_visibility_grant WHERE tenant_id = $1 AND resource_id = 104 ORDER BY role_code",
    )
    .bind(TENANT as i64)
    .fetch_all(&pool)
    .await
    .expect("read replaced grants");
    assert_eq!(roles, vec!["org_admin", "org_finance"]);

    server = repository
        .get_server(TENANT, 0, "grant-scope-server")
        .await
        .expect("reread owning server");
    server.allowed_role_codes.clear();
    let cleared = repository
        .upsert_server(server)
        .await
        .expect("clear owning server grants");
    assert!(cleared.allowed_role_codes.is_empty());
    let role_restricted: bool =
        sqlx::query_scalar("SELECT role_restricted FROM ai_mcp_server WHERE id = 104")
            .fetch_one(&pool)
            .await
            .expect("read cleared role_restricted");
    assert!(!role_restricted);
    let remaining: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM ai_mcp_visibility_grant WHERE tenant_id = $1 AND resource_id = 104",
    )
    .bind(TENANT as i64)
    .fetch_one(&pool)
    .await
    .expect("count cleared grants");
    assert_eq!(remaining, 0);

    pool.close().await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP SCHEMA \"{schema}\" CASCADE"
    )))
    .execute(&admin)
    .await
    .expect("drop MCP grant scope schema");
    admin.close().await;
}

#[tokio::test]
async fn child_queries_and_deletes_bind_the_resolved_organization() {
    let Some(url) = support::live_test_postgres_url("SDKWORK_MCP_POSTGRES_URL") else {
        return;
    };
    let admin = connect(&url).await;
    let schema = format!(
        "mcp_child_lane_scope_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    );
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA \"{schema}\"")))
        .execute(&admin)
        .await
        .expect("create MCP child lane schema");
    let pool = connect(&url).await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "SET search_path TO \"{schema}\""
    )))
    .execute(&pool)
    .await
    .expect("set MCP child lane search path");
    sqlx::raw_sql(BASELINE)
        .execute(&pool)
        .await
        .expect("apply MCP baseline");

    insert_server_in_org(
        &pool,
        101,
        0,
        "org-zero-server",
        "2026-01-01",
        "2026-01-01",
    )
    .await;
    insert_server_in_org(
        &pool,
        102,
        42,
        "org-42-server",
        "2026-01-01",
        "2026-01-01",
    )
    .await;
    insert_connector_in_org(&pool, 401, 0, 101, "north").await;
    insert_connector_in_org(&pool, 402, 42, 102, "north").await;
    insert_tool_in_org(&pool, 501, 0, 101, 401, "north.search", "Org zero tool").await;
    insert_tool_in_org(&pool, 502, 42, 102, 402, "north.search", "Org 42 tool").await;
    insert_resource_in_org(
        &pool,
        601,
        0,
        101,
        401,
        "north.docs",
        "https://org-zero.invalid/docs",
    )
    .await;
    insert_resource_in_org(
        &pool,
        602,
        42,
        102,
        402,
        "north.docs",
        "https://org-42.invalid/docs",
    )
    .await;
    insert_prompt_in_org(
        &pool,
        701,
        0,
        101,
        401,
        "north.summarize",
        "Org zero prompt",
    )
    .await;
    insert_prompt_in_org(
        &pool,
        702,
        42,
        102,
        402,
        "north.summarize",
        "Org 42 prompt",
    )
    .await;
    insert_invocation_in_org(&pool, 801, 0, 101, "org-zero.invoke").await;
    insert_invocation_in_org(&pool, 802, 42, 102, "org-42.invoke").await;

    let repository = SqlxMcpRepository::new(pool.clone());

    let zero_connectors = repository
        .list_connectors(TENANT, 0, 101)
        .await
        .expect("tenant-level connector list");
    assert_eq!(zero_connectors.len(), 1);
    assert_eq!(zero_connectors[0].id, 401);
    let (org_connectors, total) = repository
        .list_connectors_page(TENANT, 42, 102, None, 20, 0)
        .await
        .expect("organization connector page");
    assert_eq!(total, 1);
    assert_eq!(org_connectors[0].id, 402);
    assert_eq!(org_connectors[0].organization_id, 42);
    assert!(matches!(
        repository.get_connector(TENANT, 42, 101, "north").await,
        Err(McpServiceError::NotFound(_))
    ));

    let zero_tools = repository
        .list_tools(TENANT, 0, 101, true)
        .await
        .expect("tenant-level tool list");
    assert_eq!(zero_tools.len(), 1);
    assert_eq!(zero_tools[0].name, "Org zero tool");
    let org_tools = repository
        .list_tools(TENANT, 42, 102, true)
        .await
        .expect("organization tool list");
    assert_eq!(org_tools.len(), 1);
    assert_eq!(org_tools[0].name, "Org 42 tool");
    assert!(matches!(
        repository
            .get_tool(TENANT, 42, 101, "north.search")
            .await,
        Err(McpServiceError::NotFound(_))
    ));

    let zero_resources = repository
        .list_resources(TENANT, 0, 101, true)
        .await
        .expect("tenant-level resource list");
    assert_eq!(zero_resources.len(), 1);
    assert_eq!(zero_resources[0].uri, "https://org-zero.invalid/docs");
    let org_resources = repository
        .list_resources(TENANT, 42, 102, true)
        .await
        .expect("organization resource list");
    assert_eq!(org_resources.len(), 1);
    assert_eq!(org_resources[0].uri, "https://org-42.invalid/docs");
    assert!(matches!(
        repository
            .get_resource(TENANT, 42, 101, "north.docs")
            .await,
        Err(McpServiceError::NotFound(_))
    ));

    let zero_prompts = repository
        .list_prompts(TENANT, 0, 101, true)
        .await
        .expect("tenant-level prompt list");
    assert_eq!(zero_prompts.len(), 1);
    assert_eq!(zero_prompts[0].name, "Org zero prompt");
    let org_prompts = repository
        .list_prompts(TENANT, 42, 102, true)
        .await
        .expect("organization prompt list");
    assert_eq!(org_prompts.len(), 1);
    assert_eq!(org_prompts[0].name, "Org 42 prompt");
    assert!(matches!(
        repository
            .get_prompt(TENANT, 42, 101, "north.summarize")
            .await,
        Err(McpServiceError::NotFound(_))
    ));

    let (zero_invocations, zero_total) = repository
        .list_invocations(TENANT, 0, None, None, None, 20, 0)
        .await
        .expect("tenant-level invocation page");
    assert_eq!(zero_total, 1);
    assert_eq!(zero_invocations[0].id, 801);
    let (org_invocations, org_total) = repository
        .list_invocations(TENANT, 42, None, None, None, 20, 0)
        .await
        .expect("organization invocation page");
    assert_eq!(org_total, 1);
    assert_eq!(org_invocations[0].id, 802);

    for error in [
        repository
            .delete_connector(TENANT, 42, 101, "north")
            .await
            .expect_err("foreign connector delete is denied"),
        repository
            .delete_tool(TENANT, 42, 101, "north.search")
            .await
            .expect_err("foreign tool delete is denied"),
        repository
            .delete_resource(TENANT, 42, 101, "north.docs")
            .await
            .expect_err("foreign resource delete is denied"),
        repository
            .delete_prompt(TENANT, 42, 101, "north.summarize")
            .await
            .expect_err("foreign prompt delete is denied"),
    ] {
        assert!(matches!(error, McpServiceError::NotFound(_)));
    }
    assert_eq!(
        repository
            .get_connector(TENANT, 0, 101, "north")
            .await
            .expect("foreign delete did not touch the owning connector")
            .id,
        401
    );
    assert_eq!(
        repository
            .get_tool(TENANT, 0, 101, "north.search")
            .await
            .expect("foreign delete did not touch the owning tool")
            .id,
        501
    );

    // A child upsert cannot attach to a connector from another organization
    // (or another organization's server) even when the caller controls the
    // target organization's server.
    let mut cross_connector = repository
        .get_tool(TENANT, 42, 102, "north.search")
        .await
        .expect("read organization tool template");
    cross_connector.id = 0;
    cross_connector.uuid.clear();
    cross_connector.tool_key = "cross.link".to_string();
    cross_connector.connector_id = 401;
    cross_connector.version = 0;
    assert!(matches!(
        repository.upsert_tool(cross_connector).await,
        Err(McpServiceError::NotFound(_))
    ));
    assert!(matches!(
        repository
            .get_tool(TENANT, 42, 102, "cross.link")
            .await,
        Err(McpServiceError::NotFound(_))
    ));

    let mut cross_resource = repository
        .get_resource(TENANT, 42, 102, "north.docs")
        .await
        .expect("read organization resource template");
    cross_resource.id = 0;
    cross_resource.uuid.clear();
    cross_resource.resource_key = "cross.resource".to_string();
    cross_resource.connector_id = 401;
    cross_resource.version = 0;
    assert!(matches!(
        repository.upsert_resource(cross_resource).await,
        Err(McpServiceError::NotFound(_))
    ));

    let mut cross_prompt = repository
        .get_prompt(TENANT, 42, 102, "north.summarize")
        .await
        .expect("read organization prompt template");
    cross_prompt.id = 0;
    cross_prompt.uuid.clear();
    cross_prompt.prompt_key = "cross.prompt".to_string();
    cross_prompt.connector_id = 401;
    cross_prompt.version = 0;
    assert!(matches!(
        repository.upsert_prompt(cross_prompt).await,
        Err(McpServiceError::NotFound(_))
    ));

    let mut new_tool = repository
        .get_tool(TENANT, 42, 102, "north.search")
        .await
        .expect("read organization tool template");
    new_tool.id = 0;
    new_tool.uuid.clear();
    new_tool.tool_key = "org42.new".to_string();
    new_tool.name = "New organization tool".to_string();
    new_tool.version = 0;
    let saved = repository
        .upsert_tool(new_tool)
        .await
        .expect("own-organization connector admits a new tool");
    assert_eq!(saved.organization_id, 42);
    assert_eq!(saved.server_id, 102);
    assert_eq!(saved.connector_id, 402);

    pool.close().await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP SCHEMA \"{schema}\" CASCADE"
    )))
    .execute(&admin)
    .await
    .expect("drop MCP child lane schema");
    admin.close().await;
}

#[tokio::test]
async fn categories_bind_the_exact_organization_lane() {
    let Some(url) = support::live_test_postgres_url("SDKWORK_MCP_POSTGRES_URL") else {
        return;
    };
    let admin = connect(&url).await;
    let schema = format!(
        "mcp_category_lane_scope_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    );
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA \"{schema}\"")))
        .execute(&admin)
        .await
        .expect("create MCP category lane schema");
    let pool = connect(&url).await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "SET search_path TO \"{schema}\""
    )))
    .execute(&pool)
    .await
    .expect("set MCP category lane search path");
    sqlx::raw_sql(BASELINE)
        .execute(&pool)
        .await
        .expect("apply MCP baseline");

    for (id, tenant_id, organization_id, code, name) in [
        (201_i64, 0_i64, 0_i64, "shared-cat", "Platform category"),
        (202_i64, TENANT as i64, 0_i64, "shared-cat", "Tenant-global category"),
        (203_i64, TENANT as i64, 0_i64, "global-only", "Global only"),
        (204_i64, TENANT as i64, 42_i64, "shared-cat", "Org 42 category"),
        (205_i64, TENANT as i64, 0_i64, "readonly-global", "Readonly global"),
    ] {
        sqlx::query(
            "INSERT INTO ai_mcp_server_category \
             (id, uuid, tenant_id, organization_id, category_code, name, created_at, updated_at) \
             VALUES ($1, $2, $3, $4, $5, $6, '2026-01-01', '2026-01-01')",
        )
        .bind(id)
        .bind(format!("uuid-category-{id}"))
        .bind(tenant_id)
        .bind(organization_id)
        .bind(code)
        .bind(name)
        .execute(&pool)
        .await
        .expect("insert organization-scoped category");
    }

    let service = McpService::new(SqlxMcpRepository::new(pool.clone()));
    let own = service
        .get_category(TENANT, 42, "shared-cat")
        .await
        .expect("organization reads its own category");
    assert_eq!(own.id, 204);
    assert_eq!(own.organization_id, 42);
    assert_eq!(own.name, "Org 42 category");

    let tenant_level = service
        .get_category(TENANT, 0, "shared-cat")
        .await
        .expect("tenant login reads the tenant-global category");
    assert_eq!(tenant_level.id, 202);
    assert_eq!(tenant_level.name, "Tenant-global category");

    assert!(matches!(
        service.get_category(TENANT, 42, "global-only").await,
        Err(McpServiceError::NotFound(_))
    ));
    let listed = service
        .list_categories(TENANT, 42)
        .await
        .expect("list organization categories");
    assert!(listed.iter().all(|category| category.organization_id == 42));
    assert!(listed.iter().any(|category| category.id == 204));
    assert!(!listed.iter().any(|category| category.id == 201 || category.id == 202));
    let tenant_listed = service
        .list_categories(TENANT, 0)
        .await
        .expect("list tenant-global categories");
    assert!(tenant_listed
        .iter()
        .all(|category| category.organization_id == 0));
    assert!(!tenant_listed.iter().any(|category| category.id == 201 || category.id == 204));

    let update_error = service
        .update_category(
            TENANT,
            42,
            "global-only",
            McpCategoryUpdate {
                name: Some("Hijacked".to_string()),
                ..Default::default()
            },
        )
        .await
        .expect_err("another scope's category is not writable from an organization lane");
    assert!(matches!(update_error, McpServiceError::NotFound(_)));
    let fallback_name: String =
        sqlx::query_scalar("SELECT name FROM ai_mcp_server_category WHERE id = 203")
            .fetch_one(&pool)
            .await
        .expect("read tenant-global category after denied update");
    assert_eq!(fallback_name, "Global only");

    let mut override_record = own.clone();
    override_record.id = 0;
    override_record.uuid.clear();
    override_record.category_code = "global-only".to_string();
    override_record.name = "Org 42 override".to_string();
    override_record.version = 0;
    override_record.created_at.clear();
    override_record.updated_at.clear();
    let saved = service
        .upsert_category(override_record)
        .await
        .expect("POST creates the caller's own category without updating another scope");
    assert_eq!(saved.organization_id, 42);
    assert_eq!(saved.name, "Org 42 override");
    let fallback_name: String =
        sqlx::query_scalar("SELECT name FROM ai_mcp_server_category WHERE id = 203")
            .fetch_one(&pool)
            .await
        .expect("reread tenant-global category after own create");
    assert_eq!(fallback_name, "Global only");
    let reread = service
        .get_category(TENANT, 42, "global-only")
        .await
        .expect("organization category is readable in its own lane");
    assert_eq!(reread.organization_id, 42);
    assert_eq!(reread.name, "Org 42 override");

    assert!(matches!(
        service
            .delete_category(TENANT, 42, "readonly-global")
            .await,
        Err(McpServiceError::NotFound(_))
    ));
    assert!(matches!(
        service
            .move_category(TENANT, 42, "readonly-global", McpCategoryMoveDirection::Up)
            .await,
        Err(McpServiceError::NotFound(_))
    ));
    let readonly_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM ai_mcp_server_category WHERE id = 205 AND deleted_at IS NULL",
    )
    .fetch_one(&pool)
    .await
        .expect("read tenant-global category after denied delete/move");
    assert_eq!(readonly_count, 1);
    let platform_name: String =
        sqlx::query_scalar("SELECT name FROM ai_mcp_server_category WHERE id = 201")
            .fetch_one(&pool)
            .await
            .expect("reread platform category");
    assert_eq!(platform_name, "Platform category");

    pool.close().await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP SCHEMA \"{schema}\" CASCADE"
    )))
    .execute(&admin)
    .await
    .expect("drop MCP category lane schema");
    admin.close().await;
}

#[tokio::test]
async fn catalog_entries_bind_the_exact_organization_scope_with_shadowed_fallback() {
    let Some(url) = support::live_test_postgres_url("SDKWORK_MCP_POSTGRES_URL") else {
        return;
    };
    let admin = connect(&url).await;
    let schema = format!(
        "mcp_catalog_lane_scope_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    );
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA \"{schema}\"")))
        .execute(&admin)
        .await
        .expect("create MCP catalog lane schema");
    let pool = connect(&url).await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "SET search_path TO \"{schema}\""
    )))
    .execute(&pool)
    .await
    .expect("set MCP catalog lane search path");
    sqlx::raw_sql(BASELINE)
        .execute(&pool)
        .await
        .expect("apply MCP baseline");

    for (id, organization_id, entry_key, published, sort_order) in [
        (601_i64, 0_i64, "shared", true, 1_i32),
        (602_i64, 42_i64, "shared", true, 2_i32),
        (603_i64, 42_i64, "org42-only", true, 3_i32),
        (604_i64, 7_i64, "shared", true, 4_i32),
        (605_i64, 0_i64, "hidden", false, 5_i32),
    ] {
        sqlx::query(
            "INSERT INTO ai_mcp_catalog_entry \
             (id, uuid, tenant_id, organization_id, entry_key, name, published, sort_order, created_at, updated_at) \
             VALUES ($1, $2, $3, $4, $5, $5, $6, $7, '2026-01-01', '2026-01-01')",
        )
        .bind(id)
        .bind(format!("uuid-entry-{id}"))
        .bind(TENANT as i64)
        .bind(organization_id)
        .bind(entry_key)
        .bind(published)
        .bind(sort_order)
        .execute(&pool)
        .await
        .expect("insert scoped catalog entry");
    }

    let service = McpService::new(SqlxMcpRepository::new(pool.clone()));
    let tenant_page = service
        .list_catalog_entries(TENANT, 0, None, None, 20, 0)
        .await
        .expect("tenant-level catalog page");
    assert_eq!(tenant_page.1, 1);
    assert_eq!(
        tenant_page
            .0
            .iter()
            .map(|entry| (entry.entry_key.as_str(), entry.organization_id))
            .collect::<Vec<_>>(),
        [("shared", 0)]
    );

    let organization_page = service
        .list_catalog_entries(TENANT, 42, None, None, 20, 0)
        .await
        .expect("organization catalog page");
    assert_eq!(organization_page.1, 2);
    assert_eq!(
        organization_page
            .0
            .iter()
            .map(|entry| (entry.entry_key.as_str(), entry.organization_id))
            .collect::<Vec<_>>(),
        [("shared", 42), ("org42-only", 42)]
    );
    let foreign_organization_page = service
        .list_catalog_entries(TENANT, 7, None, None, 20, 0)
        .await
        .expect("foreign organization catalog page");
    assert_eq!(foreign_organization_page.1, 1);
    assert_eq!(
        foreign_organization_page
            .0
            .iter()
            .map(|entry| (entry.entry_key.as_str(), entry.organization_id))
            .collect::<Vec<_>>(),
        [("shared", 7)]
    );

    assert_eq!(
        service
            .get_catalog_entry(TENANT, 42, "shared")
            .await
            .expect("organization override read")
            .expect("organization entry shadows the tenant-global row")
            .organization_id,
        42
    );
    assert_eq!(
        service
            .get_catalog_entry(TENANT, 7, "shared")
            .await
            .expect("foreign organization override read")
            .expect("each organization resolves its own override")
            .organization_id,
        7
    );
    assert_eq!(
        service
            .get_catalog_entry(TENANT, 0, "shared")
            .await
            .expect("tenant read")
            .expect("tenant login reads the tenant-global row")
            .organization_id,
        0
    );
    assert_eq!(
        service
            .get_catalog_entry(TENANT, 42, "org42-only")
            .await
            .expect("organization own read")
            .expect("organization entry is visible in its own lane")
            .organization_id,
        42
    );
    assert!(service
        .get_catalog_entry(TENANT, 0, "org42-only")
        .await
        .expect("tenant read of organization key")
        .is_none());
    assert!(service
        .get_catalog_entry(TENANT, 7, "org42-only")
        .await
        .expect("foreign organization read")
        .is_none());
    assert!(service
        .get_catalog_entry(TENANT, 42, "hidden")
        .await
        .expect("unpublished read")
        .is_none());

    pool.close().await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP SCHEMA \"{schema}\" CASCADE"
    )))
    .execute(&admin)
    .await
    .expect("drop MCP catalog lane schema");
    admin.close().await;
}
