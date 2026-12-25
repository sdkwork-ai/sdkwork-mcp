//! Shared HTTP helpers and record builders for MCP route crates.

pub mod health;
pub mod http;
pub mod list_query;
pub mod record_builders;
mod response;
mod service_ops;

pub use health::{healthz_with_state, livez, readyz_with_state, DbReadinessCheck};
pub use http::{
    resolve_tenant_id, resolve_tenant_id_from_context, SharedMcpService, TENANT_HEADER,
};
pub use list_query::{
    FeaturedShelfListQuery, McpAdminPromptListQuery, McpAdminResourceListQuery,
    McpAdminServerSummaryQuery, McpAdminToolListQuery, McpInvocationListQuery, SdkWorkListQuery,
};
pub use response::{
    finish_api_json, finish_created_json, finish_no_content, item_data, ok_json, page_data,
    page_data_from_total, paginate_items, ApiProblem, ApiResult,
};
pub use service_ops::{
    append_invocation, apply_category_template, apply_data_template, catalog_visibility,
    catalog_visible_server, delete_category,
    delete_connector, delete_featured_shelf, delete_prompt, delete_resource, delete_server,
    delete_tool, get_catalog_entry, get_catalog_server, get_category, get_connector, get_prompt,
    get_resource, get_server, get_tool, get_visibility_policy, import_public_category,
    import_public_featured_shelf, import_public_server, list_catalog_categories,
    list_catalog_entries, list_catalog_servers, list_categories, list_connectors,
    list_featured_shelves, list_featured_shelves_admin, list_invocations, list_owned_servers,
    list_prompts, list_public_categories, list_public_server_publications, list_public_servers,
    list_resources, list_servers, list_tools, mcp_featured_scope, move_category,
    publish_public_server, retrieve_category_templates, retrieve_data_templates,
    set_categories_status,
    set_servers_status, summarize_servers,
    unpublish_public_server, update_category, update_visibility_policy, upsert_category,
    upsert_connector, upsert_featured_shelf, upsert_prompt, upsert_resource, upsert_server,
    upsert_tool, BulkSetStatusResult, CatalogScope,
};

pub fn gateway_mount() -> axum::Router {
    axum::Router::new()
}
