pub const OP_LIST_SERVERS: &str = "mcp.listServers";
pub const OP_GET_SERVER: &str = "mcp.getServer";
pub const OP_LIST_CONNECTORS: &str = "mcp.listConnectors";
pub const OP_GET_CONNECTOR: &str = "mcp.getConnector";
pub const OP_LIST_TOOLS: &str = "mcp.listTools";
pub const OP_GET_TOOL: &str = "mcp.getTool";
pub const OP_LIST_RESOURCES: &str = "mcp.listResources";
pub const OP_GET_RESOURCE: &str = "mcp.getResource";
pub const OP_LIST_PROMPTS: &str = "mcp.listPrompts";
pub const OP_GET_PROMPT: &str = "mcp.getPrompt";
pub const OP_LIST_INVOCATIONS: &str = "mcp.listInvocations";

pub const OP_LIST_CATEGORIES: &str = "mcp.listCategories";
pub const OP_UPSERT_CATEGORY: &str = "mcp.admin.upsertCategory";

pub const OP_CREATE_SERVER: &str = "mcp.admin.createServer";
pub const OP_UPDATE_SERVER: &str = "mcp.admin.updateServer";
pub const OP_DELETE_SERVER: &str = "mcp.admin.deleteServer";
pub const OP_SET_SERVERS_STATUS: &str = "mcpAdmin.setServersStatus";
pub const OP_SET_CATEGORIES_STATUS: &str = "mcpAdmin.setCategoriesStatus";
pub const OP_UPSERT_CONNECTOR: &str = "mcp.admin.upsertConnector";
pub const OP_DELETE_CONNECTOR: &str = "mcp.admin.deleteConnector";
pub const OP_UPSERT_TOOL: &str = "mcp.admin.upsertTool";
pub const OP_UPSERT_RESOURCE: &str = "mcp.admin.upsertResource";
pub const OP_UPSERT_PROMPT: &str = "mcp.admin.upsertPrompt";
pub const OP_APPEND_INVOCATION: &str = "mcp.admin.appendInvocation";
pub const OP_GET_VISIBILITY_POLICY: &str = "mcpAdmin.getVisibilityPolicy";
pub const OP_UPDATE_VISIBILITY_POLICY: &str = "mcpAdmin.updateVisibilityPolicy";
