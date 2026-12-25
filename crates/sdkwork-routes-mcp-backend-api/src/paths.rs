pub const LIVEZ: &str = "/livez";
pub const READYZ: &str = "/readyz";
pub const HEALTHZ: &str = "/healthz";

pub const ADMIN_CATEGORIES_LIST: &str = "/backend/v3/api/mcp/categories";
pub const ADMIN_PUBLIC_CATEGORIES_LIST: &str = "/backend/v3/api/mcp/categories/public";
pub const ADMIN_PUBLIC_CATEGORY_IMPORT: &str =
    "/backend/v3/api/mcp/categories/public/{categoryCode}/import";
pub const ADMIN_CATEGORY_TEMPLATES_RETRIEVE: &str =
    "/backend/v3/api/mcp/categories/templates";
pub const ADMIN_CATEGORY_TEMPLATE_APPLY: &str =
    "/backend/v3/api/mcp/categories/templates/{templateCode}/apply";
pub const ADMIN_DATA_TEMPLATES_RETRIEVE: &str = "/backend/v3/api/mcp/server_templates";
pub const ADMIN_DATA_TEMPLATE_APPLY: &str =
    "/backend/v3/api/mcp/server_templates/{templateCode}/apply";
pub const ADMIN_CATEGORY_UPSERT: &str = "/backend/v3/api/mcp/categories";
pub const ADMIN_CATEGORY_GET: &str = "/backend/v3/api/mcp/categories/{categoryCode}";
pub const ADMIN_CATEGORY_UPDATE: &str = "/backend/v3/api/mcp/categories/{categoryCode}";
pub const ADMIN_CATEGORY_MOVE: &str = "/backend/v3/api/mcp/categories/{categoryCode}/move";
pub const ADMIN_CATEGORY_DELETE: &str = "/backend/v3/api/mcp/categories/{categoryCode}";

pub const ADMIN_SERVERS_LIST: &str = "/backend/v3/api/mcp/servers";
pub const ADMIN_PUBLIC_SERVERS_LIST: &str = "/backend/v3/api/mcp/servers/public";
pub const ADMIN_PUBLIC_SERVER_IMPORT: &str =
    "/backend/v3/api/mcp/servers/public/{serverKey}/import";
pub const ADMIN_PUBLIC_SERVER_PUBLISH: &str =
    "/backend/v3/api/mcp/servers/public/{serverKey}/publish";
pub const ADMIN_PUBLIC_SERVER_UNPUBLISH: &str =
    "/backend/v3/api/mcp/servers/public/{serverKey}/unpublish";
pub const ADMIN_PUBLIC_SERVER_PUBLICATIONS: &str =
    "/backend/v3/api/mcp/servers/public/publications";
pub const ADMIN_SERVERS_SUMMARY: &str = "/backend/v3/api/mcp/servers/summary";
pub const ADMIN_SERVERS_BULK_STATUS: &str = "/backend/v3/api/mcp/servers/bulk_status";
pub const ADMIN_CATEGORIES_BULK_STATUS: &str = "/backend/v3/api/mcp/categories/bulk_status";
pub const ADMIN_SERVER_CREATE: &str = "/backend/v3/api/mcp/servers";
pub const ADMIN_SERVER_UPDATE: &str = "/backend/v3/api/mcp/servers/{serverKey}";
pub const ADMIN_SERVER_DELETE: &str = "/backend/v3/api/mcp/servers/{serverKey}";
pub const ADMIN_CONNECTORS_LIST: &str = "/backend/v3/api/mcp/servers/{serverId}/connectors";
pub const ADMIN_CONNECTOR_UPSERT: &str = "/backend/v3/api/mcp/servers/{serverId}/connectors";
pub const ADMIN_CONNECTOR_GET: &str =
    "/backend/v3/api/mcp/servers/{serverId}/connectors/{connectorKey}";
pub const ADMIN_CONNECTOR_DELETE: &str =
    "/backend/v3/api/mcp/servers/{serverId}/connectors/{connectorKey}";
pub const ADMIN_TOOLS_LIST: &str = "/backend/v3/api/mcp/servers/{serverId}/tools";
pub const ADMIN_TOOL_UPSERT: &str = "/backend/v3/api/mcp/servers/{serverId}/tools";
pub const ADMIN_TOOL_GET: &str = "/backend/v3/api/mcp/servers/{serverId}/tools/{toolKey}";
pub const ADMIN_TOOL_DELETE: &str = "/backend/v3/api/mcp/servers/{serverId}/tools/{toolKey}";
pub const ADMIN_RESOURCES_LIST: &str = "/backend/v3/api/mcp/servers/{serverId}/resources";
pub const ADMIN_RESOURCE_UPSERT: &str = "/backend/v3/api/mcp/servers/{serverId}/resources";
pub const ADMIN_RESOURCE_GET: &str =
    "/backend/v3/api/mcp/servers/{serverId}/resources/{resourceKey}";
pub const ADMIN_RESOURCE_DELETE: &str =
    "/backend/v3/api/mcp/servers/{serverId}/resources/{resourceKey}";
pub const ADMIN_PROMPTS_LIST: &str = "/backend/v3/api/mcp/servers/{serverId}/prompts";
pub const ADMIN_PROMPT_UPSERT: &str = "/backend/v3/api/mcp/servers/{serverId}/prompts";
pub const ADMIN_PROMPT_GET: &str = "/backend/v3/api/mcp/servers/{serverId}/prompts/{promptKey}";
pub const ADMIN_PROMPT_DELETE: &str = "/backend/v3/api/mcp/servers/{serverId}/prompts/{promptKey}";
pub const ADMIN_INVOCATIONS_LIST: &str = "/backend/v3/api/mcp/invocations";
pub const ADMIN_INVOCATIONS_APPEND: &str = "/backend/v3/api/mcp/invocations";
pub const ADMIN_VISIBILITY_POLICY: &str = "/backend/v3/api/mcp/visibility_policy";

/// Curated MCP shelves: MCP's own catalog segment under the admin prefix, so a
/// composed gateway can mount every catalog's featured route family side by side.
pub const ADMIN_FEATURED_SHELVES_LIST: &str = "/backend/v3/api/mcp/featured_shelves";
pub const ADMIN_PUBLIC_FEATURED_SHELVES_LIST: &str =
    "/backend/v3/api/mcp/featured_shelves/public";
pub const ADMIN_PUBLIC_FEATURED_SHELF_IMPORT: &str =
    "/backend/v3/api/mcp/featured_shelves/public/{shelfCode}/import";
pub const ADMIN_FEATURED_SHELF: &str = "/backend/v3/api/mcp/featured_shelves/{scope}/{shelfCode}";
