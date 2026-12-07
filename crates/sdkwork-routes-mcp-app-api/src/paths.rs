pub const LIVEZ: &str = "/livez";
pub const READYZ: &str = "/readyz";
pub const HEALTHZ: &str = "/healthz";

pub const CATEGORIES_LIST: &str = "/app/v3/api/mcp/categories";

/// Marketplace connector catalog: published entries with nested servers and
/// prompts.
pub const CATALOG_ENTRIES_LIST: &str = "/app/v3/api/mcp/catalog/entries";
/// One marketplace connector catalog entry by `entry_key`, drafts included.
pub const CATALOG_ENTRY_GET: &str = "/app/v3/api/mcp/catalog/entries/{entryKey}";
/// The whole published connector catalog in one body, revalidated by `ETag`.
pub const CATALOG_SNAPSHOT: &str = "/app/v3/api/mcp/catalog/snapshot";

pub const SERVERS_LIST: &str = "/app/v3/api/mcp/servers";
pub const SERVERS_OWNED_LIST: &str = "/app/v3/api/mcp/servers/owned";
pub const SERVER_GET: &str = "/app/v3/api/mcp/servers/{serverKey}";
pub const SERVER_TOOLS_LIST: &str = "/app/v3/api/mcp/servers/{serverId}/tools";
pub const SERVER_TOOL_GET: &str = "/app/v3/api/mcp/servers/{serverId}/tools/{toolKey}";
pub const SERVER_RESOURCES_LIST: &str = "/app/v3/api/mcp/servers/{serverId}/resources";
pub const SERVER_RESOURCE_GET: &str = "/app/v3/api/mcp/servers/{serverId}/resources/{resourceKey}";
pub const SERVER_PROMPTS_LIST: &str = "/app/v3/api/mcp/servers/{serverId}/prompts";
pub const SERVER_PROMPT_GET: &str = "/app/v3/api/mcp/servers/{serverId}/prompts/{promptKey}";
pub const SERVER_CONNECTORS_UPSERT: &str = "/app/v3/api/mcp/servers/{serverId}/connectors";
pub const SERVER_CONNECTORS_DELETE: &str =
    "/app/v3/api/mcp/servers/{serverId}/connectors/{connectorKey}";
pub const INVOCATIONS_LIST: &str = "/app/v3/api/mcp/invocations";

/// Curated MCP shelves: the unified featured-curation read shared by every
/// catalog.
pub const FEATURED_SHELVES_LIST: &str = "/app/v3/api/mcp/featured_shelves";
