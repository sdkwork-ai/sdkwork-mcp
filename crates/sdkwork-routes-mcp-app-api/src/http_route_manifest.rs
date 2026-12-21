use sdkwork_mcp_contract::{
    PERM_CONNECTORS_CREATE, PERM_CONNECTORS_DELETE, PERM_INVOCATIONS_READ, PERM_MARKETPLACE_READ,
    PERM_SERVERS_CREATE, PERM_SERVERS_DELETE, PERM_SERVERS_UPDATE,
};
use sdkwork_web_core::{HttpMethod, HttpRoute, HttpRouteManifest};

const fn mcp_route(
    method: HttpMethod,
    path: &'static str,
    operation_id: &'static str,
    permission: &'static str,
) -> HttpRoute {
    HttpRoute::dual_token(method, path, "mcp", operation_id).with_required_permission(permission)
}

const HTTP_ROUTES: &[HttpRoute] = &[
    mcp_route(
        HttpMethod::Get,
        "/app/v3/api/mcp/categories",
        "categories.list",
        PERM_MARKETPLACE_READ,
    ),
    mcp_route(
        HttpMethod::Get,
        "/app/v3/api/mcp/catalog/entries",
        "catalog.entries.list",
        PERM_MARKETPLACE_READ,
    ),
    mcp_route(
        HttpMethod::Get,
        "/app/v3/api/mcp/catalog/entries/{entryKey}",
        "catalog.entries.retrieve",
        PERM_MARKETPLACE_READ,
    ),
    mcp_route(
        HttpMethod::Get,
        "/app/v3/api/mcp/catalog/snapshot",
        "mcp.getCatalogSnapshot",
        PERM_MARKETPLACE_READ,
    ),
    mcp_route(
        HttpMethod::Get,
        "/app/v3/api/mcp/servers",
        "servers.list",
        PERM_MARKETPLACE_READ,
    ),
    mcp_route(
        HttpMethod::Post,
        "/app/v3/api/mcp/servers",
        "servers.create",
        PERM_SERVERS_CREATE,
    ),
    mcp_route(
        HttpMethod::Get,
        "/app/v3/api/mcp/servers/owned",
        "servers.owned.list",
        PERM_MARKETPLACE_READ,
    ),
    mcp_route(
        HttpMethod::Get,
        "/app/v3/api/mcp/servers/{serverKey}",
        "servers.retrieve",
        PERM_MARKETPLACE_READ,
    ),
    mcp_route(
        HttpMethod::Patch,
        "/app/v3/api/mcp/servers/{serverKey}",
        "servers.update",
        PERM_SERVERS_UPDATE,
    ),
    mcp_route(
        HttpMethod::Delete,
        "/app/v3/api/mcp/servers/{serverKey}",
        "servers.delete",
        PERM_SERVERS_DELETE,
    ),
    mcp_route(
        HttpMethod::Get,
        "/app/v3/api/mcp/servers/{serverId}/tools",
        "servers.tools.list",
        PERM_MARKETPLACE_READ,
    ),
    mcp_route(
        HttpMethod::Get,
        "/app/v3/api/mcp/servers/{serverId}/tools/{toolKey}",
        "servers.tools.retrieve",
        PERM_MARKETPLACE_READ,
    ),
    mcp_route(
        HttpMethod::Get,
        "/app/v3/api/mcp/servers/{serverId}/resources",
        "servers.resources.list",
        PERM_MARKETPLACE_READ,
    ),
    mcp_route(
        HttpMethod::Get,
        "/app/v3/api/mcp/servers/{serverId}/resources/{resourceKey}",
        "servers.resources.retrieve",
        PERM_MARKETPLACE_READ,
    ),
    mcp_route(
        HttpMethod::Get,
        "/app/v3/api/mcp/servers/{serverId}/prompts",
        "servers.prompts.list",
        PERM_MARKETPLACE_READ,
    ),
    mcp_route(
        HttpMethod::Get,
        "/app/v3/api/mcp/servers/{serverId}/prompts/{promptKey}",
        "servers.prompts.retrieve",
        PERM_MARKETPLACE_READ,
    ),
    mcp_route(
        HttpMethod::Post,
        "/app/v3/api/mcp/servers/{serverId}/connectors",
        "servers.connectors.create",
        PERM_CONNECTORS_CREATE,
    ),
    mcp_route(
        HttpMethod::Delete,
        "/app/v3/api/mcp/servers/{serverId}/connectors/{connectorKey}",
        "servers.connectors.delete",
        PERM_CONNECTORS_DELETE,
    ),
    mcp_route(
        HttpMethod::Get,
        "/app/v3/api/mcp/invocations",
        "invocations.list",
        PERM_INVOCATIONS_READ,
    ),
    mcp_route(
        HttpMethod::Get,
        "/app/v3/api/mcp/featured_shelves",
        "featuredShelves.list",
        PERM_MARKETPLACE_READ,
    ),
];

pub fn app_route_manifest() -> HttpRouteManifest {
    HttpRouteManifest::new(HTTP_ROUTES)
}
