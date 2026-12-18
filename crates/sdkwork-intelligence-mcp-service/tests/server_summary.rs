//! Focused `summarize_servers` behavior over the deterministic in-memory
//! repository: the summary aggregates every matching row (not one page) under
//! the same filters and resolved tenant/organization scope as the admin list.

use sdkwork_intelligence_mcp_service::{InMemoryMcpRepository, McpService};
use sdkwork_mcp_contract::{
    McpDataScope, McpHealthStatus, McpLifecycleStatus, McpServerRecord, McpTransportKind,
    McpVisibility,
};
use sdkwork_utils_rust::CatalogViewFilter;

const TENANT: u64 = 900_001;
const OTHER_TENANT: u64 = 900_002;
const ORG: u64 = 41;
const OTHER_ORG: u64 = 42;

fn server(
    id: u64,
    tenant_id: u64,
    organization_id: u64,
    key: &str,
    category: &str,
    lifecycle_status: McpLifecycleStatus,
    roles: &[&str],
    soft_deleted: bool,
) -> McpServerRecord {
    McpServerRecord {
        id,
        uuid: format!("uuid-{id}"),
        tenant_id,
        organization_id,
        owner_user_id: 1,
        server_key: key.to_string(),
        name: key.to_string(),
        description: None,
        category_id: None,
        category_code: Some(category.to_string()),
        transport: McpTransportKind::Http,
        visibility: McpVisibility::Organization,
        data_scope: McpDataScope::Organization,
        latest_connector_id: None,
        published_connector_id: None,
        health_status: McpHealthStatus::Unknown,
        last_checked_at: None,
        last_error_masked: None,
        lifecycle_status,
        tags: Vec::new(),
        allowed_role_codes: roles.iter().map(|role| role.to_string()).collect(),
        icon_ref: None,
        cover_ref: String::new(),
        screenshot_refs: Vec::new(),
        published_at: None,
        deprecated_at: None,
        version: 1,
        created_at: format!("2026-01-{:02}T00:00:00Z", (id % 28) + 1),
        updated_at: format!("2026-01-{:02}T00:00:00Z", (id % 28) + 1),
        created_by: 1,
        updated_by: 1,
        deleted_at: soft_deleted.then(|| "2026-02-01T00:00:00Z".to_string()),
    }
}

fn seed(repository: &InMemoryMcpRepository) {
    use McpLifecycleStatus::{Active, Deleted, Disabled, Draft};

    // In-scope rows: three active, one disabled, one draft, one role-restricted.
    repository.seed_server(server(
        101,
        TENANT,
        ORG,
        "search-web-1",
        "data-retrieval",
        Active,
        &[],
        false,
    ));
    repository.seed_server(server(
        102,
        TENANT,
        ORG,
        "search-web-2",
        "data-retrieval",
        Disabled,
        &[],
        false,
    ));
    repository.seed_server(server(
        103,
        TENANT,
        ORG,
        "search-web-3",
        "data-retrieval",
        Active,
        &["org_auditor"],
        false,
    ));
    repository.seed_server(server(
        104,
        TENANT,
        ORG,
        "search-web-4",
        "data-retrieval",
        Draft,
        &[],
        false,
    ));
    repository.seed_server(server(
        105,
        TENANT,
        ORG,
        "code-active",
        "code-development",
        Active,
        &[],
        false,
    ));
    repository.seed_server(server(
        110,
        TENANT,
        ORG,
        "restricted-finance",
        "code-development",
        Active,
        &["org_finance"],
        false,
    ));
    // Soft-deleted rows (either marker) and other scopes must never count.
    repository.seed_server(server(
        106,
        TENANT,
        ORG,
        "soft-deleted-web",
        "data-retrieval",
        Active,
        &[],
        true,
    ));
    repository.seed_server(server(
        107,
        TENANT,
        ORG,
        "status-deleted-web",
        "data-retrieval",
        Deleted,
        &[],
        false,
    ));
    repository.seed_server(server(
        108,
        TENANT,
        OTHER_ORG,
        "other-org-web",
        "data-retrieval",
        Active,
        &[],
        false,
    ));
    repository.seed_server(server(
        109,
        OTHER_TENANT,
        ORG,
        "other-tenant-web",
        "data-retrieval",
        Active,
        &[],
        false,
    ));
}

fn service() -> McpService<InMemoryMcpRepository> {
    let repository = InMemoryMcpRepository::new();
    seed(&repository);
    McpService::new(repository)
}

fn all_data() -> CatalogViewFilter {
    CatalogViewFilter::all_data()
}

#[tokio::test]
async fn summary_aggregates_every_matching_row_not_one_page() {
    let service = service();
    let summary = service
        .summarize_servers(TENANT, ORG, &all_data(), None, None)
        .await
        .expect("summary");
    assert_eq!(summary.total, 6);
    assert_eq!(summary.active, 4);
    assert_eq!(summary.disabled, 1);

    // Three real pages of the list all report the same filtered total, and the
    // single summary equals that total instead of one page's length.
    for (offset, expected_len) in [(0, 2), (2, 2), (4, 2), (6, 0)] {
        let (items, total) = service
            .list_servers_page(TENANT, ORG, &all_data(), None, None, 2, offset)
            .await
            .expect("admin page");
        assert_eq!(total, i64::try_from(summary.total).expect("count fits"));
        assert_eq!(items.len(), expected_len);
    }
}

#[tokio::test]
async fn summary_respects_keyword_category_role_and_lifecycle_filters() {
    let service = service();
    let all = all_data();

    let keyword = service
        .summarize_servers(TENANT, ORG, &all, Some("web"), None)
        .await
        .expect("keyword summary");
    assert_eq!((keyword.total, keyword.active, keyword.disabled), (4, 2, 1));

    let category_filter = CatalogViewFilter::from_query(Some("data-retrieval"), None);
    let category = service
        .summarize_servers(TENANT, ORG, &category_filter, None, None)
        .await
        .expect("category summary");
    assert_eq!(
        (category.total, category.active, category.disabled),
        (4, 2, 1)
    );

    let role_filter = CatalogViewFilter::from_query(None, Some("org_auditor"));
    let role = service
        .summarize_servers(TENANT, ORG, &role_filter, None, None)
        .await
        .expect("role summary");
    assert_eq!((role.total, role.active, role.disabled), (5, 3, 1));

    let disabled = service
        .summarize_servers(TENANT, ORG, &all, None, Some(McpLifecycleStatus::Disabled))
        .await
        .expect("disabled summary");
    assert_eq!(
        (disabled.total, disabled.active, disabled.disabled),
        (1, 0, 1)
    );

    let active = service
        .summarize_servers(TENANT, ORG, &all, None, Some(McpLifecycleStatus::Active))
        .await
        .expect("active summary");
    assert_eq!((active.total, active.active, active.disabled), (4, 4, 0));

    let draft = service
        .summarize_servers(TENANT, ORG, &all, None, Some(McpLifecycleStatus::Draft))
        .await
        .expect("draft summary");
    assert_eq!((draft.total, draft.active, draft.disabled), (1, 0, 0));

    // Composed filters narrow the same aggregate and still match the list total.
    let composed = service
        .summarize_servers(
            TENANT,
            ORG,
            &role_filter,
            Some("web"),
            Some(McpLifecycleStatus::Active),
        )
        .await
        .expect("composed summary");
    assert_eq!(
        (composed.total, composed.active, composed.disabled),
        (2, 2, 0)
    );
    let (_, list_total) = service
        .list_servers_page(
            TENANT,
            ORG,
            &role_filter,
            Some("web"),
            Some(McpLifecycleStatus::Active),
            1,
            0,
        )
        .await
        .expect("composed list page");
    assert_eq!(
        list_total,
        i64::try_from(composed.total).expect("count fits")
    );
}

#[tokio::test]
async fn summary_stays_inside_the_resolved_tenant_and_organization_scope() {
    let service = service();

    let other_org = service
        .summarize_servers(TENANT, OTHER_ORG, &all_data(), None, None)
        .await
        .expect("other organization summary");
    assert_eq!(
        (other_org.total, other_org.active, other_org.disabled),
        (1, 1, 0)
    );

    let other_tenant = service
        .summarize_servers(OTHER_TENANT, ORG, &all_data(), None, None)
        .await
        .expect("other tenant summary");
    assert_eq!(
        (
            other_tenant.total,
            other_tenant.active,
            other_tenant.disabled
        ),
        (1, 1, 0)
    );

    // The TENANT login sentinel is its own `0` lane, never every organization.
    let tenant_lane = service
        .summarize_servers(TENANT, 0, &all_data(), None, None)
        .await
        .expect("tenant-global lane summary");
    assert_eq!(
        (tenant_lane.total, tenant_lane.active, tenant_lane.disabled),
        (0, 0, 0)
    );

    let (_, foreign_list_total) = service
        .list_servers_page(OTHER_TENANT, ORG, &all_data(), None, None, 1, 0)
        .await
        .expect("other tenant page");
    assert_eq!(
        foreign_list_total,
        i64::try_from(other_tenant.total).expect("count fits")
    );
}
