use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;

use sdkwork_intelligence_mcp_repository_sqlx::SqlxMcpRepository;
use sdkwork_intelligence_mcp_service::McpRepository;
use sdkwork_utils_rust::CatalogViewQuery;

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
        "INSERT INTO mcp_featured_shelf \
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
        "INSERT INTO mcp_featured_shelf_item \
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
    let url = match std::env::var("SDKWORK_MCP_POSTGRES_URL") {
        Ok(value) if !value.trim().is_empty() => value,
        _ => return,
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
        .list_servers(TENANT)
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
        .list_connectors_page(TENANT, 101, None, 20, 0)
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
        .list_connectors(TENANT, 101)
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
        .list_tools(TENANT, 101, true)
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
        .list_resources(TENANT, 101, true)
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
        .list_prompts(TENANT, 101, true)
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
