//! Live PostgreSQL proof for the backend-admin server summary.
//!
//! Runs only when `SDKWORK_MCP_POSTGRES_URL` points at a disposable test
//! database; the test creates and drops its own schema. The same assertions
//! are covered without a database by the SQL-shape unit test and the
//! in-memory service tests, so an unset URL skips rather than fakes a pass.

use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;

use sdkwork_intelligence_mcp_repository_sqlx::SqlxMcpRepository;
use sdkwork_intelligence_mcp_service::McpRepository;
use sdkwork_mcp_contract::McpLifecycleStatus;
use sdkwork_utils_rust::CatalogViewFilter;

const BASELINE: &str =
    include_str!("../../../database/ddl/baseline/postgres/0001_mcp_baseline.sql");
const TENANT: u64 = 100_001;
const OTHER_TENANT: u64 = 100_002;
const ORG: u64 = 41;
const OTHER_ORG: u64 = 42;

async fn connect(url: &str) -> PgPool {
    PgPoolOptions::new()
        // One connection keeps the session-scoped `search_path` on every query.
        .max_connections(1)
        .connect(url)
        .await
        .expect("connect MCP PostgreSQL test database")
}

#[allow(clippy::too_many_arguments)]
async fn insert_server(
    pool: &PgPool,
    id: i64,
    tenant_id: u64,
    organization_id: u64,
    key: &str,
    category: &str,
    lifecycle_status: i16,
    role_restricted: bool,
    deleted: bool,
) {
    sqlx::query(
        "INSERT INTO ai_mcp_server \
         (id, uuid, tenant_id, organization_id, server_key, name, description, category_code, \
          role_restricted, tags_json, lifecycle_status, created_at, updated_at, deleted_at) \
         VALUES ($1, $2, $3, $4, $5, $5, $6, $7, $8, '[]'::jsonb, $9, \
                 '2026-01-01'::timestamptz, '2026-01-01'::timestamptz, \
                 CASE WHEN $10 THEN '2026-02-01'::timestamptz ELSE NULL END)",
    )
    .bind(id)
    .bind(format!("uuid-server-{id}"))
    .bind(tenant_id as i64)
    .bind(organization_id as i64)
    .bind(key)
    .bind(format!("{key} keyword description"))
    .bind(category)
    .bind(role_restricted)
    .bind(lifecycle_status)
    .bind(deleted)
    .execute(pool)
    .await
    .expect("insert server summary test row");
}

async fn grant_role(pool: &PgPool, tenant_id: u64, server_id: i64, role_code: &str) {
    sqlx::query(
        "INSERT INTO mcp_visibility_grant (tenant_id, resource_id, role_code) VALUES ($1, $2, $3)",
    )
    .bind(tenant_id as i64)
    .bind(server_id)
    .bind(role_code)
    .execute(pool)
    .await
    .expect("insert server summary role grant");
}

async fn assert_summary_matches_list(
    repository: &SqlxMcpRepository,
    tenant_id: u64,
    organization_id: u64,
    filter: &CatalogViewFilter,
    keyword: Option<&str>,
    lifecycle_status: Option<McpLifecycleStatus>,
    expected: (u64, u64, u64),
) {
    let summary = repository
        .summarize_servers(
            tenant_id,
            organization_id,
            filter,
            keyword,
            lifecycle_status,
        )
        .await
        .expect("admin server summary executes");
    assert_eq!(
        (summary.total, summary.active, summary.disabled),
        expected,
        "summary total/active/disabled for tenant={tenant_id} org={organization_id}"
    );
    let (_, list_total) = repository
        .list_servers_page(
            tenant_id,
            organization_id,
            filter,
            keyword,
            lifecycle_status,
            1,
            0,
        )
        .await
        .expect("admin server page executes");
    assert_eq!(
        i64::try_from(summary.total).expect("summary total fits i64"),
        list_total,
        "the summary total must equal the list total for the same filters"
    );
}

/// `mcpAdmin.summarizeServers` must aggregate the whole filtered result set
/// across pages, apply every list filter, exclude soft-deleted rows and stay
/// inside the resolved tenant and exact organization lane.
#[tokio::test]
async fn server_summary_aggregates_across_pages_filters_and_the_resolved_scope() {
    let url = match std::env::var("SDKWORK_MCP_POSTGRES_URL") {
        Ok(value) if !value.trim().is_empty() => value,
        _ => return,
    };
    let admin = connect(&url).await;
    let schema = format!(
        "mcp_server_summary_check_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    );
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA \"{schema}\"")))
        .execute(&admin)
        .await
        .expect("create MCP server summary schema");

    let pool = connect(&url).await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "SET search_path TO \"{schema}\""
    )))
    .execute(&pool)
    .await
    .expect("set MCP server summary search path");
    sqlx::raw_sql(BASELINE)
        .execute(&pool)
        .await
        .expect("apply MCP baseline");

    // In-scope rows: four active (one role-restricted), one disabled, one draft.
    insert_server(
        &pool,
        101,
        TENANT,
        ORG,
        "web-a",
        "data-retrieval",
        1,
        false,
        false,
    )
    .await;
    insert_server(
        &pool,
        102,
        TENANT,
        ORG,
        "web-b",
        "data-retrieval",
        2,
        false,
        false,
    )
    .await;
    insert_server(
        &pool,
        103,
        TENANT,
        ORG,
        "web-c",
        "data-retrieval",
        1,
        true,
        false,
    )
    .await;
    insert_server(
        &pool,
        104,
        TENANT,
        ORG,
        "web-d",
        "data-retrieval",
        0,
        false,
        false,
    )
    .await;
    insert_server(
        &pool,
        105,
        TENANT,
        ORG,
        "code-e",
        "code-development",
        1,
        false,
        false,
    )
    .await;
    insert_server(
        &pool,
        106,
        TENANT,
        ORG,
        "restricted-f",
        "code-development",
        1,
        true,
        false,
    )
    .await;
    grant_role(&pool, TENANT, 103, "org_auditor").await;
    grant_role(&pool, TENANT, 106, "org_finance").await;
    // Soft-deleted rows: both markers are excluded.
    insert_server(
        &pool,
        107,
        TENANT,
        ORG,
        "deleted-g",
        "data-retrieval",
        1,
        false,
        true,
    )
    .await;
    insert_server(
        &pool,
        108,
        TENANT,
        ORG,
        "status-deleted-h",
        "data-retrieval",
        4,
        false,
        false,
    )
    .await;
    // Other organization and other tenant rows must never enter the scope.
    insert_server(
        &pool,
        109,
        TENANT,
        OTHER_ORG,
        "other-org-i",
        "data-retrieval",
        1,
        false,
        false,
    )
    .await;
    insert_server(
        &pool,
        110,
        OTHER_TENANT,
        ORG,
        "other-tenant-j",
        "data-retrieval",
        1,
        false,
        false,
    )
    .await;

    let repository = SqlxMcpRepository::new(pool.clone());
    let all = CatalogViewFilter::all_data();

    let summary = repository
        .summarize_servers(TENANT, ORG, &all, None, None)
        .await
        .expect("admin server summary executes");
    assert_eq!((summary.total, summary.active, summary.disabled), (6, 4, 1));

    // Three two-row pages and a past-the-end page all carry the same total,
    // while the summary equals it instead of one page's row count.
    let mut keys = Vec::new();
    for offset in [0_i64, 2, 4, 6] {
        let (items, total) = repository
            .list_servers_page(TENANT, ORG, &all, None, None, 2, offset)
            .await
            .expect("admin server page executes");
        assert_eq!(total, 6);
        keys.extend(items.into_iter().map(|item| item.server_key));
    }
    keys.sort();
    assert_eq!(
        keys.iter().map(String::as_str).collect::<Vec<_>>(),
        vec!["code-e", "restricted-f", "web-a", "web-b", "web-c", "web-d"]
    );

    assert_summary_matches_list(&repository, TENANT, ORG, &all, Some("web"), None, (4, 2, 1)).await;

    let data_retrieval = CatalogViewFilter::from_query(Some("data-retrieval"), None);
    assert_summary_matches_list(
        &repository,
        TENANT,
        ORG,
        &data_retrieval,
        None,
        None,
        (4, 2, 1),
    )
    .await;

    let auditor = CatalogViewFilter::from_query(None, Some("org_auditor"));
    assert_summary_matches_list(&repository, TENANT, ORG, &auditor, None, None, (5, 3, 1)).await;

    assert_summary_matches_list(
        &repository,
        TENANT,
        ORG,
        &all,
        None,
        Some(McpLifecycleStatus::Disabled),
        (1, 0, 1),
    )
    .await;
    assert_summary_matches_list(
        &repository,
        TENANT,
        ORG,
        &all,
        None,
        Some(McpLifecycleStatus::Active),
        (4, 4, 0),
    )
    .await;
    assert_summary_matches_list(
        &repository,
        TENANT,
        ORG,
        &all,
        None,
        Some(McpLifecycleStatus::Draft),
        (1, 0, 0),
    )
    .await;

    // Composed filters narrow the same aggregate.
    assert_summary_matches_list(
        &repository,
        TENANT,
        ORG,
        &auditor,
        Some("web"),
        Some(McpLifecycleStatus::Active),
        (2, 2, 0),
    )
    .await;

    // Exact lane scoping: another organization, another tenant and the
    // tenant-global `0` sentinel each see only their own rows.
    assert_summary_matches_list(&repository, TENANT, OTHER_ORG, &all, None, None, (1, 1, 0)).await;
    assert_summary_matches_list(&repository, OTHER_TENANT, ORG, &all, None, None, (1, 1, 0)).await;
    assert_summary_matches_list(&repository, TENANT, 0, &all, None, None, (0, 0, 0)).await;

    pool.close().await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP SCHEMA \"{schema}\" CASCADE"
    )))
    .execute(&admin)
    .await
    .expect("drop MCP server summary schema");
    admin.close().await;
}
