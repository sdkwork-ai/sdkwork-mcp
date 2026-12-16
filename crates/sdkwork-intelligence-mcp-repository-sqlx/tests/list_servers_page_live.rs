use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;

use sdkwork_intelligence_mcp_repository_sqlx::SqlxMcpRepository;
use sdkwork_intelligence_mcp_service::McpRepository;
use sdkwork_mcp_contract::McpLifecycleStatus;
use sdkwork_utils_rust::CatalogViewQuery;

const BASELINE: &str =
    include_str!("../../../database/ddl/baseline/postgres/0001_mcp_baseline.sql");
const SEED: &str = include_str!("../../../database/seeds/common/002_agent_catalog.sql");

async fn connect(url: &str) -> PgPool {
    PgPoolOptions::new()
        // One connection keeps the session-scoped `search_path` on every query.
        .max_connections(1)
        .connect(url)
        .await
        .expect("connect MCP PostgreSQL test database")
}

/// The backend-admin server page (`mcpAdmin.listServers`) must execute against
/// a real PostgreSQL instance: the page statement, every bind and the row
/// mapper all run here, so a parameter-numbering or type drift between the SQL
/// text and its binds fails this test instead of answering HTTP 500 in
/// production (trace `a58d7ecf-93ab-4772-9b73-3192df36fc0e` on
/// `GET /backend/v3/api/mcp/servers`).
#[tokio::test]
async fn admin_server_page_executes_with_every_filter_combination() {
    let url = match std::env::var("SDKWORK_MCP_POSTGRES_URL") {
        Ok(value) if !value.trim().is_empty() => value,
        _ => return,
    };
    let admin = connect(&url).await;
    let schema = format!(
        "mcp_server_page_check_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    );
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA \"{schema}\"")))
        .execute(&admin)
        .await
        .expect("create MCP server page schema");

    let pool = connect(&url).await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "SET search_path TO \"{schema}\""
    )))
    .execute(&pool)
    .await
    .expect("set MCP server page search path");
    sqlx::raw_sql(BASELINE)
        .execute(&pool)
        .await
        .expect("apply MCP baseline");
    sqlx::raw_sql(SEED)
        .execute(&pool)
        .await
        .expect("apply MCP server catalog seed");

    let repository = SqlxMcpRepository::new(pool.clone());
    let filter = CatalogViewQuery {
        category_code: None,
        role_codes: None,
    }
    .to_filter();

    let (items, total) = repository
        .list_servers_page(100001, 0, &filter, None, None, 20, 0)
        .await
        .expect("admin server page without filters must execute");
    assert!(total > 0, "the catalog seed must land server rows");
    assert_eq!(items.len() as i64, total.min(20));

    let (items, total) = repository
        .list_servers_page(
            100001,
            0,
            &filter,
            Some("web"),
            Some(McpLifecycleStatus::Draft),
            20,
            0,
        )
        .await
        .expect("admin server page with keyword and lifecycle binds must execute");
    assert!(
        total > 0,
        "seeded draft servers must match the keyword page"
    );
    assert!(!items.is_empty());

    let (items, total) = repository
        .list_servers_page(100001, 0, &filter, None, None, 1, 10_000)
        .await
        .expect("past-the-end admin server page must execute its total fallback");
    assert!(items.is_empty());
    assert!(
        total > 0,
        "the fallback must still report the filtered total"
    );

    pool.close().await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP SCHEMA \"{schema}\" CASCADE"
    )))
    .execute(&admin)
    .await
    .expect("drop MCP server page schema");
    admin.close().await;
}
