use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;

use sdkwork_intelligence_mcp_repository_sqlx::SqlxMcpRepository;
use sdkwork_intelligence_mcp_service::{
    FeaturedShelfMemberCommand, McpRepository, UpsertFeaturedShelfCommand,
};
use sdkwork_utils_rust::data_visibility::{VisibilityFilter, VisibilityPolicy, VisibilityViewer};

const BASELINE: &str =
    include_str!("../../../database/ddl/baseline/postgres/0001_mcp_baseline.sql");
const FEATURED_MIGRATION: &str =
    include_str!("../../../database/migrations/postgres/0006_mcp_featured_shelves.up.sql");

async fn connect(url: &str) -> PgPool {
    PgPoolOptions::new()
        // One connection keeps the session-scoped `search_path` on every query.
        .max_connections(1)
        .connect(url)
        .await
        .expect("connect MCP PostgreSQL test database")
}

/// Exercises the MCP visibility migration and policy store against a real
/// PostgreSQL instance. The catalog role predicate itself is covered by the
/// repository unit tests; this test proves the table shape, default policy, and
/// optimistic version update the HTTP layer depends on.
#[tokio::test]
async fn visibility_policy_round_trips_and_rejects_stale_versions() {
    let url = match std::env::var("SDKWORK_MCP_POSTGRES_URL") {
        Ok(value) if !value.trim().is_empty() => value,
        _ => return,
    };
    let admin = connect(&url).await;
    let schema = format!(
        "mcp_visibility_check_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    );
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA \"{schema}\"")))
        .execute(&admin)
        .await
        .expect("create MCP visibility schema");

    let pool = connect(&url).await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "SET search_path TO \"{schema}\""
    )))
    .execute(&pool)
    .await
    .expect("set MCP visibility search path");
    sqlx::raw_sql(BASELINE)
        .execute(&pool)
        .await
        .expect("apply MCP baseline");

    let repository = SqlxMcpRepository::new(pool.clone());
    let default = repository
        .get_visibility_policy(100001)
        .await
        .expect("read default MCP policy");
    assert!(!default.role_restriction_enabled);
    assert_eq!(default.version, 1);

    let enabled = repository
        .update_visibility_policy(100001, true, 1, 42)
        .await
        .expect("enable MCP role restriction");
    assert!(enabled.role_restriction_enabled);
    // The first toggle materializes the default row at version 1; the next
    // write advances it.
    assert_eq!(enabled.version, 1);
    assert_eq!(enabled.updated_by, 42);

    let reread = repository
        .get_visibility_policy(100001)
        .await
        .expect("reread MCP policy");
    assert!(reread.role_restriction_enabled);
    assert_eq!(reread.version, 1);

    let disabled = repository
        .update_visibility_policy(100001, false, 1, 43)
        .await
        .expect("disable MCP role restriction");
    assert!(!disabled.role_restriction_enabled);
    assert_eq!(disabled.version, 2);
    assert_eq!(disabled.updated_by, 43);

    assert!(
        repository
            .update_visibility_policy(100001, true, 1, 42)
            .await
            .is_err(),
        "a stale expected version must be rejected"
    );

    sqlx::query(
        "INSERT INTO ai_mcp_server \
             (id, uuid, tenant_id, server_key, name, visibility, lifecycle_status, role_restricted) \
         VALUES \
             (1, 'mcp-open', 100001, 'mcp.open', 'Open', 'public', 1, FALSE), \
             (2, 'mcp-roled', 100001, 'mcp.roled', 'Roled', 'public', 1, TRUE)",
    )
    .execute(&pool)
    .await
    .expect("seed MCP catalog servers");
    sqlx::query(
        "INSERT INTO mcp_visibility_grant (tenant_id, resource_id, role_code) \
         VALUES (100001, 2, 'org_finance')",
    )
    .execute(&pool)
    .await
    .expect("grant the restricted MCP server");

    let no_roles = VisibilityFilter::new(
        &VisibilityPolicy::role_restricted(),
        VisibilityViewer::default(),
    );
    assert!(repository
        .get_catalog_server(100001, 0, 0, "mcp.open", &no_roles)
        .await
        .expect("read open server")
        .is_some());
    assert!(
        repository
            .get_catalog_server(100001, 0, 0, "mcp.roled", &no_roles)
            .await
            .expect("read restricted server")
            .is_none(),
        "a viewer without the granted role must not see the server"
    );
    let finance = VisibilityFilter::new(
        &VisibilityPolicy::role_restricted(),
        VisibilityViewer::new(vec!["org_finance".to_string()]),
    );
    assert!(
        repository
            .get_catalog_server(100001, 0, 0, "mcp.roled", &finance)
            .await
            .expect("read granted server")
            .is_some(),
        "the matching role must see the server through the real SQL predicate"
    );

    let tables: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM information_schema.tables \
         WHERE table_schema = current_schema() \
           AND table_name IN ('mcp_visibility_policy', 'mcp_visibility_grant')",
    )
    .fetch_one(&pool)
    .await
    .expect("count MCP visibility tables");
    assert_eq!(tables, 2);

    let role_restricted_column: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM information_schema.columns \
         WHERE table_schema = current_schema() AND table_name = 'ai_mcp_server' \
           AND column_name = 'role_restricted'",
    )
    .fetch_one(&pool)
    .await
    .expect("count MCP role_restricted column");
    assert_eq!(role_restricted_column, 1);

    let legacy_column: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM information_schema.columns \
         WHERE table_schema = current_schema() AND table_name = 'ai_mcp_server' \
           AND column_name = 'allowed_role_codes'",
    )
    .fetch_one(&pool)
    .await
    .expect("count legacy MCP role column");
    assert_eq!(legacy_column, 0, "the JSON role column must be gone");

    pool.close().await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP SCHEMA \"{schema}\" CASCADE"
    )))
    .execute(&admin)
    .await
    .expect("drop MCP visibility schema");
    admin.close().await;
}

#[tokio::test]
async fn featured_shelves_migration_creates_the_curation_tables() {
    let url = match std::env::var("SDKWORK_MCP_POSTGRES_URL") {
        Ok(value) if !value.trim().is_empty() => value,
        _ => return,
    };
    let admin = connect(&url).await;
    let schema = format!(
        "mcp_featured_check_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    );
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA \"{schema}\"")))
        .execute(&admin)
        .await
        .expect("create MCP featured schema");
    let pool = connect(&url).await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "SET search_path TO \"{schema}\""
    )))
    .execute(&pool)
    .await
    .expect("set MCP featured search path");
    sqlx::raw_sql(BASELINE)
        .execute(&pool)
        .await
        .expect("apply MCP baseline");
    sqlx::raw_sql(FEATURED_MIGRATION)
        .execute(&pool)
        .await
        .expect("apply MCP featured migration");

    let repository = SqlxMcpRepository::new(pool.clone());
    let stored = repository
        .upsert_featured_shelf(
            100001,
            42,
            &UpsertFeaturedShelfCommand {
                scope: "mcp".to_string(),
                shelf_code: "audience-check".to_string(),
                kind: "collection".to_string(),
                title: "Audience check".to_string(),
                description: None,
                title_locales: serde_json::json!({}),
                description_locales: serde_json::json!({}),
                artwork_url: None,
                sort_order: 10,
                visibility: Some("organization".to_string()),
                allowed_role_codes: vec!["org_finance".to_string()],
                members: vec![FeaturedShelfMemberCommand {
                    item_key: "mcp.demo.alpha".to_string(),
                    sort_order: 10,
                    install_with_collection: true,
                    display_name: None,
                    display_description: None,
                }],
            },
        )
        .await
        .expect("store one MCP shelf");
    assert_eq!(stored.organization_id, 0);
    assert_eq!(stored.created_by, 42);
    let admin_shelves = repository
        .list_featured_shelves_admin(100001, "mcp")
        .await
        .expect("read the MCP admin projection");
    assert_eq!(admin_shelves.len(), 1);
    assert_eq!(admin_shelves[0].created_by, 42);
    assert_eq!(admin_shelves[0].allowed_role_codes, ["org_finance"]);

    let tables: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM information_schema.tables \
         WHERE table_schema = current_schema() \
           AND table_name IN ('mcp_featured_shelf', 'mcp_featured_shelf_item')",
    )
    .fetch_one(&pool)
    .await
    .expect("count MCP featured tables");
    assert_eq!(tables, 2);

    let kind_constraint: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM information_schema.table_constraints \
         WHERE constraint_schema = current_schema() \
           AND table_name = 'mcp_featured_shelf' AND constraint_type = 'CHECK'",
    )
    .fetch_one(&pool)
    .await
    .expect("count MCP featured checks");
    assert!(kind_constraint >= 1);

    pool.close().await;
    sqlx::query(sqlx::AssertSqlSafe(format!("DROP SCHEMA \"{schema}\" CASCADE")))
        .execute(&admin)
        .await
        .expect("drop MCP featured schema");
    admin.close().await;
}
