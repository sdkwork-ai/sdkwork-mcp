use std::sync::Arc;

use axum::Router;
use sdkwork_iam_web_adapter::IamWebRequestContextResolver;
use sdkwork_web_axum::{with_web_request_context, WebFrameworkLayer};
use sdkwork_web_core::{
    DefaultRateLimitPolicyResolver, DomainContextInjector, WebRequestContext,
    WebRequestContextProfile,
};

use crate::http_route_manifest::app_route_manifest;
use crate::paths;
use crate::McpAppRequestContext;

pub fn mcp_public_path_prefixes() -> Vec<String> {
    vec![
        paths::LIVEZ.to_owned(),
        paths::READYZ.to_owned(),
        paths::HEALTHZ.to_owned(),
    ]
}

#[derive(Clone, Default)]
pub struct McpAppContextInjector;

impl DomainContextInjector for McpAppContextInjector {
    fn inject(&self, request: &mut axum::extract::Request, context: &WebRequestContext) {
        if let Some(app_context) = mcp_app_context_from_web_request(context) {
            request.extensions_mut().insert(app_context);
        }
    }
}

fn mcp_app_context_from_web_request(context: &WebRequestContext) -> Option<McpAppRequestContext> {
    let principal = context.principal.as_ref()?;
    let tenant_id = principal.tenant_id().parse().ok()?;
    let actor_id = principal.user_id().parse().ok();
    // Canonical numeric organization scope: IAM string-plane ids
    // (`iamorg-<uuid>`) project deterministically instead of collapsing
    // enterprise sessions to the tenant sentinel.
    let organization_id = sdkwork_utils_rust::organization_scope_id(principal.organization_id());
    let session_id = principal.session_id().map(str::to_owned);
    Some(McpAppRequestContext {
        tenant_id,
        actor_id,
        organization_id,
        session_id,
        viewer_role_codes: principal.role_codes().to_vec(),
    })
}

pub fn wrap_router_with_web_framework(
    resolver: IamWebRequestContextResolver,
    router: Router,
) -> Router {
    let route_manifest = app_route_manifest();
    route_manifest
        .validate_public_path_prefixes(&mcp_public_path_prefixes())
        .expect("mcp app-api public prefixes must not cover protected manifest routes");

    let layer = WebFrameworkLayer::new(resolver)
        .with_profile(WebRequestContextProfile {
            public_path_prefixes: mcp_public_path_prefixes(),
            ..WebRequestContextProfile::default()
        })
        .with_route_manifest(route_manifest)
        .with_domain_injector(Arc::new(McpAppContextInjector))
        .with_rate_limit_resolver(Arc::new(DefaultRateLimitPolicyResolver));
    with_web_request_context(router, layer)
}

pub async fn wrap_router_with_web_framework_from_env(router: Router) -> Router {
    let resolver = sdkwork_iam_web_adapter::iam_web_request_context_resolver_from_env().await;
    wrap_router_with_web_framework(resolver, router)
}

#[cfg(test)]
mod tests {
    use sdkwork_web_core::{
        ServerRequestId, WebApiSurface, WebAuthMode, WebRequestContext, WebRequestPrincipal,
        WebTransportFacts,
    };

    use super::*;

    fn request_context(role_codes: Vec<String>, path: &str) -> WebRequestContext {
        let principal = WebRequestPrincipal::builder()
            .tenant_id("100001")
            .organization_id(Some("42".to_string()))
            .user_id("30")
            .app_id("sdkwork-cloudrouter")
            .role_codes(role_codes)
            .build();
        WebRequestContext {
            request_id: ServerRequestId("mcp-app-context-test".to_owned()),
            api_surface: WebApiSurface::AppApi,
            auth_mode: WebAuthMode::DualToken,
            principal: Some(principal),
            transport: WebTransportFacts {
                path: path.to_owned(),
                method: "GET".to_owned(),
                auth_token_present: true,
                access_token_present: true,
                api_key_present: false,
                ingress_token_present: false,
                oauth_bearer_present: false,
                agent_token_present: false,
            },
            locale: None,
            client_kind: None,
            operation: None,
            trace_id: Some("mcp-app-context-trace".to_owned()),
            idempotency_key: None,
        }
    }

    #[test]
    fn principals_iam_roles_are_projected_into_the_app_context() {
        let context = request_context(
            vec!["Org_Finance".to_string(), "org_admin".to_string()],
            "/app/v3/api/mcp/featured_shelves",
        );
        let app = mcp_app_context_from_web_request(&context)
            .expect("an authenticated principal yields the app context");
        assert_eq!(app.tenant_id, 100_001);
        assert_eq!(app.actor_id, Some(30));
        assert_eq!(app.organization_id, Some(42));
        // Roles come only from the verified principal, not from the query.
        assert_eq!(app.viewer_role_codes, ["Org_Finance", "org_admin"]);
    }

    #[test]
    fn query_role_codes_are_not_projected_as_viewer_roles() {
        let context = request_context(
            Vec::new(),
            "/app/v3/api/mcp/featured_shelves?role_codes=org_finance",
        );
        let app = mcp_app_context_from_web_request(&context)
            .expect("an authenticated principal yields the app context");
        assert!(app.viewer_role_codes.is_empty());
    }
}
