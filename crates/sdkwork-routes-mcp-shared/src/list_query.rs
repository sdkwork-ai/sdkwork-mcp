use serde::Deserialize;

use sdkwork_mcp_contract::McpLifecycleStatus;
use sdkwork_utils_rust::{CatalogViewFilter, CatalogViewQuery};

use crate::response::ApiProblem;

/// Trims a free-text query value; blank means absent.
fn trimmed_query_value(value: Option<&str>) -> Option<&str> {
    value
        .map(str::trim)
        .filter(|candidate| !candidate.is_empty())
}

/// Parses the backend-admin lifecycle narrowing. Unknown values and `deleted`
/// (soft-deleted rows are never listable) are a typed `40003` rejection instead
/// of a silently widened listing.
fn parse_lifecycle_status_filter(
    raw: Option<&str>,
) -> Result<Option<McpLifecycleStatus>, ApiProblem> {
    let Some(raw) = trimmed_query_value(raw) else {
        return Ok(None);
    };
    match raw.to_ascii_lowercase().as_str() {
        "draft" => Ok(Some(McpLifecycleStatus::Draft)),
        "active" => Ok(Some(McpLifecycleStatus::Active)),
        "disabled" => Ok(Some(McpLifecycleStatus::Disabled)),
        "archived" => Ok(Some(McpLifecycleStatus::Archived)),
        _ => Err(ApiProblem::invalid_parameter(format!(
            "lifecycle_status must be one of draft, active, disabled, archived; got {raw}"
        ))),
    }
}

/// Standard GET list query parameters (`API_SPEC.md` section 14.1) plus the
/// catalog view filters (`category_code`, `role_codes`).
#[derive(Debug, Default, Deserialize)]
pub struct SdkWorkListQuery {
    #[serde(
        default,
        deserialize_with = "sdkwork_utils_rust::serde_query_int::option_i32"
    )]
    pub page: Option<i32>,
    #[serde(
        default,
        deserialize_with = "sdkwork_utils_rust::serde_query_int::option_i32"
    )]
    pub page_size: Option<i32>,
    pub cursor: Option<String>,
    pub q: Option<String>,
    /// Optional lifecycle narrowing for the backend-admin listings
    /// (`draft|active|disabled|archived`). The application catalog surfaces
    /// never read it: their store queries already pin `active`, so a disabled
    /// server cannot re-enter the market through this parameter.
    pub lifecycle_status: Option<String>,
    /// Shared catalog view vocabulary: one category code from the registry
    /// (`all` keeps every category) plus the comma-separated IAM role codes of
    /// the signed-in caller (empty keeps the "all data" view).
    #[serde(flatten)]
    pub catalog: CatalogViewQuery,
}

impl SdkWorkListQuery {
    pub fn validate(&self) -> Result<(), ApiProblem> {
        let cursor = self
            .cursor
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty());
        if cursor.is_some() {
            return Err(ApiProblem::bad_request(
                "cursor pagination is not supported yet; use page and page_size",
            ));
        }
        // An out-of-range window is rejected (`40003`) rather than clamped: a
        // client that asked for more rows than the operation serves must learn
        // it, not silently receive a smaller page.
        sdkwork_utils_rust::http_api::validated_offset_list_params(
            self.page.map(i64::from),
            self.page_size.map(i64::from),
        )
        .map(|_| ())
        .map_err(|_| {
            ApiProblem::invalid_parameter(format!(
                "page must be between 1 and {}, page_size must be between 1 and {}",
                sdkwork_utils_rust::http_api::MAX_LIST_PAGE,
                sdkwork_utils_rust::http_api::MAX_LIST_PAGE_SIZE
            ))
        })
    }

    pub fn effective_page_size(&self) -> i32 {
        self.page_size.unwrap_or(20).clamp(1, 200)
    }

    pub fn effective_page(&self) -> i32 {
        self.page.unwrap_or(1).max(1)
    }

    pub fn search_keyword(&self) -> Option<&str> {
        trimmed_query_value(self.q.as_deref())
    }

    /// Parses the admin lifecycle narrowing. Unknown values and `deleted`
    /// (soft-deleted rows are never listable) are a typed `40003` rejection
    /// instead of a silently widened listing.
    pub fn lifecycle_status_filter(&self) -> Result<Option<McpLifecycleStatus>, ApiProblem> {
        parse_lifecycle_status_filter(self.lifecycle_status.as_deref())
    }

    /// Normalized catalog view: `all`/blank keeps every category, and an empty
    /// role scope keeps the "all data" view. Values are canonical lowercase.
    pub fn catalog_filter(&self) -> CatalogViewFilter {
        self.catalog.to_filter()
    }
}

/// Backend-admin server summary query: exactly the filters of `listServers`
/// without its pagination window (`q`, `category_code`, `role_codes`,
/// `lifecycle_status`).
///
/// There is no page, page size or cursor: the summary is one aggregate over
/// the whole filtered result set, so accepting a page window here would be an
/// unused binding and an invitation to misread the totals as page-local.
#[derive(Debug, Default, Deserialize)]
pub struct McpAdminServerSummaryQuery {
    pub q: Option<String>,
    pub lifecycle_status: Option<String>,
    /// Shared catalog view vocabulary: one category code (`all` keeps every
    /// category) and the comma-separated IAM role codes of the caller.
    #[serde(flatten)]
    pub catalog: CatalogViewQuery,
}

impl McpAdminServerSummaryQuery {
    pub fn search_keyword(&self) -> Option<&str> {
        trimmed_query_value(self.q.as_deref())
    }

    /// Same validation as the list's lifecycle narrowing: unknown values and
    /// `deleted` are a typed `40003` rejection.
    pub fn lifecycle_status_filter(&self) -> Result<Option<McpLifecycleStatus>, ApiProblem> {
        parse_lifecycle_status_filter(self.lifecycle_status.as_deref())
    }

    /// Normalized catalog view: `all`/blank keeps every category, and an empty
    /// role scope keeps the "all data" view.
    pub fn catalog_filter(&self) -> CatalogViewFilter {
        self.catalog.to_filter()
    }
}

/// Curated-shelf list query: the shared list window plus the catalog `scope`.
#[derive(Debug, Default, Deserialize)]
pub struct FeaturedShelfListQuery {
    #[serde(flatten)]
    pub pagination: SdkWorkListQuery,
    /// The curated catalog scope; the MCP route defaults it to `mcp`.
    pub scope: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query_with(category_code: Option<&str>, role_codes: Option<&str>) -> SdkWorkListQuery {
        SdkWorkListQuery {
            catalog: CatalogViewQuery {
                category_code: category_code.map(str::to_string),
                role_codes: role_codes.map(str::to_string),
            },
            ..Default::default()
        }
    }

    fn roles(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn server_summary_query_shares_the_list_filters_without_pagination() {
        let query: McpAdminServerSummaryQuery = serde_json::from_str(
            r#"{"q":"  web  ","category_code":"Data-Retrieval","role_codes":"Org_Admin, org_auditor","lifecycle_status":"disabled"}"#,
        )
        .expect("summary query parses");
        assert_eq!(query.search_keyword(), Some("web"));
        assert_eq!(
            query.catalog_filter().category_code(),
            Some("data-retrieval")
        );
        assert_eq!(
            query.catalog_filter().role_codes(),
            ["org_admin".to_string(), "org_auditor".to_string()]
        );
        assert_eq!(
            query.lifecycle_status_filter().expect("known lifecycle"),
            Some(McpLifecycleStatus::Disabled)
        );
    }

    #[test]
    fn server_summary_query_rejects_an_unknown_or_deleted_lifecycle() {
        for raw in ["deleted", "bogus"] {
            let query = McpAdminServerSummaryQuery {
                lifecycle_status: Some(raw.to_string()),
                ..Default::default()
            };
            assert!(query.lifecycle_status_filter().is_err());
        }
        let blank = McpAdminServerSummaryQuery {
            lifecycle_status: Some("  ".to_string()),
            ..Default::default()
        };
        assert_eq!(
            blank
                .lifecycle_status_filter()
                .expect("blank means omitted"),
            None
        );
    }

    #[test]
    fn rejects_cursor_pagination() {
        let query = SdkWorkListQuery {
            cursor: Some("cursor-1".into()),
            ..Default::default()
        };
        assert!(query.validate().is_err());
    }

    #[test]
    fn effective_page_size_defaults_and_clamps() {
        let default_query = SdkWorkListQuery::default();
        assert_eq!(default_query.effective_page_size(), 20);

        let oversized = SdkWorkListQuery {
            page_size: Some(500),
            ..Default::default()
        };
        assert_eq!(oversized.effective_page_size(), 200);
    }

    /// `PAGINATION_SPEC` §3: an out-of-range window is rejected (`40003`), not
    /// clamped — a caller that asked for more rows than the operation serves
    /// must see the failure instead of silently receiving a smaller page.
    #[test]
    fn validate_rejects_an_out_of_range_page_window() {
        for query in [
            SdkWorkListQuery {
                page: Some(0),
                ..Default::default()
            },
            SdkWorkListQuery {
                page: Some(10_001),
                ..Default::default()
            },
            SdkWorkListQuery {
                page_size: Some(0),
                ..Default::default()
            },
            SdkWorkListQuery {
                page_size: Some(201),
                ..Default::default()
            },
        ] {
            let error = query
                .validate()
                .expect_err("out-of-range paging must be rejected");
            assert!(
                format!("{error:?}").contains("page must be between 1 and"),
                "expected the invalid-parameter message, got {error:?}"
            );
        }

        assert!(SdkWorkListQuery {
            page: Some(2),
            page_size: Some(200),
            ..Default::default()
        }
        .validate()
        .is_ok());
    }

    /// The admin lifecycle narrowing parses the four listable statuses and
    /// rejects everything else (including `deleted`, whose rows are never
    /// listable) instead of silently widening the listing.
    #[test]
    fn lifecycle_status_filter_parses_only_listable_statuses() {
        let query = |value: Option<&str>| SdkWorkListQuery {
            lifecycle_status: value.map(str::to_string),
            ..Default::default()
        };
        assert_eq!(query(None).lifecycle_status_filter().expect("omitted"), None);
        assert_eq!(
            query(Some(" ")).lifecycle_status_filter().expect("blank"),
            None
        );
        assert_eq!(
            query(Some("ACTIVE"))
                .lifecycle_status_filter()
                .expect("active"),
            Some(McpLifecycleStatus::Active)
        );
        assert_eq!(
            query(Some(" disabled "))
                .lifecycle_status_filter()
                .expect("disabled"),
            Some(McpLifecycleStatus::Disabled)
        );
        assert!(query(Some("deleted")).lifecycle_status_filter().is_err());
        assert!(query(Some("bogus")).lifecycle_status_filter().is_err());
    }

    #[test]
    fn search_keyword_trims_blank_values() {
        let query = SdkWorkListQuery {
            q: Some("  ping  ".into()),
            ..Default::default()
        };
        assert_eq!(query.search_keyword(), Some("ping"));

        let blank = SdkWorkListQuery {
            q: Some("   ".into()),
            ..Default::default()
        };
        assert_eq!(blank.search_keyword(), None);
    }

    #[test]
    fn omitted_and_all_selectors_keep_the_all_data_view() {
        assert!(query_with(None, None).catalog_filter().is_all_data());
        assert!(query_with(Some("all"), Some(" "))
            .catalog_filter()
            .is_all_data());
        assert!(query_with(Some("  "), None).catalog_filter().is_all_data());
        assert!(query_with(Some("ALL"), None).catalog_filter().is_all_data());
        assert!(query_with(Some("全部"), None)
            .catalog_filter()
            .is_all_data());
        assert_eq!(
            query_with(None, None).catalog_filter().category_code(),
            None
        );
    }

    #[test]
    fn category_filter_keeps_all_for_the_all_selector() {
        let all_selector = query_with(Some("all"), None);
        assert_eq!(all_selector.catalog_filter().category_code(), None);

        let narrowed = query_with(Some(" data-retrieval "), None);
        assert_eq!(
            narrowed.catalog_filter().category_code(),
            Some("data-retrieval")
        );
        assert!(!narrowed.catalog_filter().is_all_data());
    }

    #[test]
    fn role_scope_is_empty_for_the_all_view() {
        assert!(query_with(None, None)
            .catalog_filter()
            .role_codes()
            .is_empty());
        assert_eq!(
            query_with(None, Some("org_operations, Org_Admin,,ORG_ADMIN,"))
                .catalog_filter()
                .role_codes(),
            roles(&["org_admin", "org_operations"]).as_slice()
        );
    }

    #[test]
    fn catalog_filter_composes_category_and_role_scope() {
        let filter = query_with(Some("data-retrieval"), Some("org_auditor")).catalog_filter();
        assert!(filter.allows(Some("data-retrieval"), &[]));
        assert!(filter.allows(Some("DATA-RETRIEVAL"), &roles(&["org_auditor"])));
        assert!(!filter.allows(Some("data-retrieval"), &roles(&["org_finance"])));
        assert!(!filter.allows(Some("image-processing"), &[]));
        assert!(!filter.allows(None, &[]));
    }

    #[test]
    fn camel_case_aliases_are_accepted() {
        let query: SdkWorkListQuery =
            serde_json::from_str(r#"{"categoryCode":"all","roleCodes":"org_admin"}"#)
                .expect("query deserializes");
        assert_eq!(query.catalog_filter().category_code(), None);
        assert_eq!(
            query.catalog_filter().role_codes(),
            roles(&["org_admin"]).as_slice()
        );
    }

    #[test]
    fn flatten_keeps_the_url_wire_form() {
        use axum::http::Uri;

        let uri: Uri = "/api/v1/mcp/servers?page=2&page_size=10&q=ocr&category_code=all&role_codes=org_admin%2Corg_auditor"
            .parse()
            .expect("uri parses");
        let axum::extract::Query(query) =
            axum::extract::Query::<SdkWorkListQuery>::try_from_uri(&uri)
                .expect("list query deserializes");
        assert_eq!(query.page, Some(2));
        assert_eq!(query.page_size, Some(10));
        assert_eq!(query.search_keyword(), Some("ocr"));
        assert_eq!(query.catalog_filter().category_code(), None);
        assert_eq!(
            query.catalog_filter().role_codes(),
            roles(&["org_admin", "org_auditor"]).as_slice()
        );
    }

    #[test]
    fn nested_flatten_parses_paging_and_catalog_filters() {
        use axum::http::Uri;

        // The wrapper flattens the base list query, so the numeric paging fields
        // reach the inner DTO through serde's content buffer; the shared lenient
        // reader keeps them parseable next to the catalog filters.
        let uri: Uri =
            "/api/v1/mcp/invocations?page=2&page_size=10&server_id=42&category_code=all&role_codes=org_admin"
                .parse()
                .expect("uri parses");
        let axum::extract::Query(query) =
            axum::extract::Query::<McpInvocationListQuery>::try_from_uri(&uri)
                .expect("invocation query deserializes");
        assert_eq!(query.server_id, Some(42));
        assert_eq!(query.list.page, Some(2));
        assert_eq!(query.list.page_size, Some(10));
        assert_eq!(query.list.effective_page(), 2);
        assert_eq!(query.list.effective_page_size(), 10);
        let filter = query.list.catalog_filter();
        assert_eq!(filter.category_code(), None);
        assert_eq!(filter.role_codes(), roles(&["org_admin"]).as_slice());
        assert!(!filter.is_all_data());
    }

    #[test]
    fn nested_flatten_still_rejects_junk_paging() {
        use axum::http::Uri;

        let uri: Uri = "/api/v1/mcp/invocations?page=later"
            .parse()
            .expect("uri parses");
        assert!(axum::extract::Query::<McpInvocationListQuery>::try_from_uri(&uri).is_err());
    }

    /// The unified featured-shelves route carries the catalog scope beside the
    /// standard list window, and the nested flatten keeps both parseable from
    /// the URL.
    #[test]
    fn featured_shelf_query_parses_scope_and_paging() {
        use axum::http::Uri;

        let uri: Uri = "/api/v1/featured_shelves?scope=mcp&page=2&page_size=10&q=editor"
            .parse()
            .expect("uri parses");
        let axum::extract::Query(query) =
            axum::extract::Query::<FeaturedShelfListQuery>::try_from_uri(&uri)
                .expect("featured shelf query deserializes");
        assert_eq!(query.scope.as_deref(), Some("mcp"));
        assert_eq!(query.pagination.page, Some(2));
        assert_eq!(query.pagination.effective_page_size(), 10);
        assert_eq!(query.pagination.search_keyword(), Some("editor"));
        assert!(query.pagination.validate().is_ok());
    }

    fn admin_tool_query(wire_query: &str) -> McpAdminToolListQuery {
        use axum::http::Uri;

        let uri: Uri = format!("/api/v1/mcp/servers/42/tools?{wire_query}")
            .parse()
            .expect("uri parses");
        let axum::extract::Query(query) =
            axum::extract::Query::<McpAdminToolListQuery>::try_from_uri(&uri)
                .expect("admin tool list query deserializes");
        query
    }

    /// The admin switch keeps the app behavior as the default: omitting it, or
    /// sending `false`, lists only the enabled tools, exactly like the app
    /// surface that never sends the parameter.
    #[test]
    fn admin_tool_list_includes_disabled_only_when_asked() {
        assert!(!McpAdminToolListQuery::default().include_disabled());
        assert!(!admin_tool_query("").include_disabled());
        assert!(!admin_tool_query("include_disabled=false").include_disabled());
        assert!(admin_tool_query("include_disabled=true").include_disabled());
        assert!(admin_tool_query("includeDisabled=true").include_disabled());
    }

    /// The admin listing keeps the standard page, keyword and query validation
    /// of the wrapped list query while the switch rides beside them.
    #[test]
    fn admin_tool_list_flattens_the_standard_list_query() {
        let query = admin_tool_query("page=2&page_size=10&q=ocr&include_disabled=true");
        assert_eq!(query.list.page, Some(2));
        assert_eq!(query.list.page_size, Some(10));
        assert_eq!(query.list.effective_page(), 2);
        assert_eq!(query.list.effective_page_size(), 10);
        assert_eq!(query.list.search_keyword(), Some("ocr"));
        assert!(query.include_disabled());
        assert!(query.validate().is_ok());

        let cursor = admin_tool_query("cursor=next");
        assert!(cursor.validate().is_err(), "cursor paging stays rejected");
        let out_of_range = admin_tool_query("page=0");
        assert!(out_of_range.validate().is_err());
    }

    /// A malformed boolean is a typed request rejection, not a silent `false`.
    #[test]
    fn admin_tool_list_rejects_a_non_boolean_switch() {
        use axum::http::Uri;

        let uri: Uri = "/api/v1/mcp/servers/42/tools?include_disabled=yes"
            .parse()
            .expect("uri parses");
        assert!(axum::extract::Query::<McpAdminToolListQuery>::try_from_uri(&uri).is_err());
    }

    fn admin_resource_query(wire_query: &str) -> McpAdminResourceListQuery {
        use axum::http::Uri;

        let uri: Uri = format!("/api/v1/mcp/servers/42/resources?{wire_query}")
            .parse()
            .expect("uri parses");
        let axum::extract::Query(query) =
            axum::extract::Query::<McpAdminResourceListQuery>::try_from_uri(&uri)
                .expect("admin resource list query deserializes");
        query
    }

    fn admin_prompt_query(wire_query: &str) -> McpAdminPromptListQuery {
        use axum::http::Uri;

        let uri: Uri = format!("/api/v1/mcp/servers/42/prompts?{wire_query}")
            .parse()
            .expect("uri parses");
        let axum::extract::Query(query) =
            axum::extract::Query::<McpAdminPromptListQuery>::try_from_uri(&uri)
                .expect("admin prompt list query deserializes");
        query
    }

    /// Resources and prompts keep the same admin switch contract as tools: the
    /// default is the app behavior (enabled-only), and both the snake_case wire
    /// name and its camelCase alias turn the inclusive listing on.
    #[test]
    fn admin_resource_and_prompt_lists_include_disabled_only_when_asked() {
        assert!(!McpAdminResourceListQuery::default().include_disabled());
        assert!(!admin_resource_query("").include_disabled());
        assert!(!admin_resource_query("include_disabled=false").include_disabled());
        assert!(admin_resource_query("include_disabled=true").include_disabled());
        assert!(admin_resource_query("includeDisabled=true").include_disabled());

        assert!(!McpAdminPromptListQuery::default().include_disabled());
        assert!(!admin_prompt_query("").include_disabled());
        assert!(!admin_prompt_query("include_disabled=false").include_disabled());
        assert!(admin_prompt_query("include_disabled=true").include_disabled());
        assert!(admin_prompt_query("includeDisabled=true").include_disabled());
    }

    /// The resource and prompt admin listings keep the standard page, keyword
    /// and query validation of the wrapped list query while the switch rides
    /// beside them, so pagination and search are unchanged.
    #[test]
    fn admin_resource_and_prompt_lists_flatten_the_standard_list_query() {
        let resource = admin_resource_query("page=2&page_size=10&q=doc&include_disabled=true");
        assert_eq!(resource.list.page, Some(2));
        assert_eq!(resource.list.page_size, Some(10));
        assert_eq!(resource.list.effective_page(), 2);
        assert_eq!(resource.list.effective_page_size(), 10);
        assert_eq!(resource.list.search_keyword(), Some("doc"));
        assert!(resource.include_disabled());
        assert!(resource.validate().is_ok());

        let prompt = admin_prompt_query("page=2&page_size=10&q=summarize&include_disabled=true");
        assert_eq!(prompt.list.page, Some(2));
        assert_eq!(prompt.list.page_size, Some(10));
        assert_eq!(prompt.list.search_keyword(), Some("summarize"));
        assert!(prompt.include_disabled());
        assert!(prompt.validate().is_ok());

        assert!(
            admin_resource_query("cursor=next").validate().is_err(),
            "cursor paging stays rejected"
        );
        assert!(
            admin_prompt_query("cursor=next").validate().is_err(),
            "cursor paging stays rejected"
        );
        assert!(admin_resource_query("page=0").validate().is_err());
        assert!(admin_prompt_query("page=0").validate().is_err());
    }

    /// A malformed boolean is a typed request rejection for resources and
    /// prompts too, not a silent `false`.
    #[test]
    fn admin_resource_and_prompt_lists_reject_a_non_boolean_switch() {
        use axum::http::Uri;

        let resource: Uri = "/api/v1/mcp/servers/42/resources?include_disabled=yes"
            .parse()
            .expect("uri parses");
        assert!(
            axum::extract::Query::<McpAdminResourceListQuery>::try_from_uri(&resource).is_err()
        );

        let prompt: Uri = "/api/v1/mcp/servers/42/prompts?include_disabled=yes"
            .parse()
            .expect("uri parses");
        assert!(axum::extract::Query::<McpAdminPromptListQuery>::try_from_uri(&prompt).is_err());
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct McpInvocationListQuery {
    #[serde(flatten)]
    pub list: SdkWorkListQuery,
    pub server_id: Option<u64>,
}

impl McpInvocationListQuery {
    pub fn validate(&self) -> Result<(), ApiProblem> {
        self.list.validate()
    }
}

/// Backend-admin tool collection query: the standard list query plus the
/// admin-only `include_disabled` switch.
///
/// The app surface keeps the enabled-only tool listing, so the switch defaults
/// to `false` and the app contract never exposes it. The admin surface can ask
/// for the disabled rows of the same server, which `getTool` already reads per
/// key; pagination, ordering and the `q` keyword stay identical either way.
#[derive(Debug, Default, Deserialize)]
pub struct McpAdminToolListQuery {
    #[serde(flatten)]
    pub list: SdkWorkListQuery,
    /// `true` keeps every non-deleted tool of the server; omitted or `false`
    /// keeps the app-facing enabled-only listing.
    #[serde(default, alias = "includeDisabled")]
    pub include_disabled: Option<bool>,
}

impl McpAdminToolListQuery {
    /// Whether the caller asked for the disabled tools as well.
    pub fn include_disabled(&self) -> bool {
        self.include_disabled.unwrap_or(false)
    }

    /// Same page/cursor validation as the wrapped list query.
    pub fn validate(&self) -> Result<(), ApiProblem> {
        self.list.validate()
    }
}

/// Backend-admin resource collection query: the standard list query plus the
/// admin-only `include_disabled` switch.
///
/// The app surface keeps the enabled-only resource listing, so the switch
/// defaults to `false` and the app contract never exposes it. The admin surface
/// can ask for the disabled rows of the same server, which `getResource` already
/// reads per key; pagination, ordering and the `q` keyword stay identical either
/// way.
#[derive(Debug, Default, Deserialize)]
pub struct McpAdminResourceListQuery {
    #[serde(flatten)]
    pub list: SdkWorkListQuery,
    /// `true` keeps every non-deleted resource of the server; omitted or `false`
    /// keeps the app-facing enabled-only listing.
    #[serde(default, alias = "includeDisabled")]
    pub include_disabled: Option<bool>,
}

impl McpAdminResourceListQuery {
    /// Whether the caller asked for the disabled resources as well.
    pub fn include_disabled(&self) -> bool {
        self.include_disabled.unwrap_or(false)
    }

    /// Same page/cursor validation as the wrapped list query.
    pub fn validate(&self) -> Result<(), ApiProblem> {
        self.list.validate()
    }
}

/// Backend-admin prompt collection query: the standard list query plus the
/// admin-only `include_disabled` switch.
///
/// The app surface keeps the enabled-only prompt listing, so the switch defaults
/// to `false` and the app contract never exposes it. The admin surface can ask
/// for the disabled rows of the same server, which `getPrompt` already reads per
/// key; pagination, ordering and the `q` keyword stay identical either way.
#[derive(Debug, Default, Deserialize)]
pub struct McpAdminPromptListQuery {
    #[serde(flatten)]
    pub list: SdkWorkListQuery,
    /// `true` keeps every non-deleted prompt of the server; omitted or `false`
    /// keeps the app-facing enabled-only listing.
    #[serde(default, alias = "includeDisabled")]
    pub include_disabled: Option<bool>,
}

impl McpAdminPromptListQuery {
    /// Whether the caller asked for the disabled prompts as well.
    pub fn include_disabled(&self) -> bool {
        self.include_disabled.unwrap_or(false)
    }

    /// Same page/cursor validation as the wrapped list query.
    pub fn validate(&self) -> Result<(), ApiProblem> {
        self.list.validate()
    }
}
