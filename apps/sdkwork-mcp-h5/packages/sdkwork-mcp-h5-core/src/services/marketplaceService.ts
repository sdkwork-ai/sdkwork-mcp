import type {
  McpPromptRecord,
  McpResourceRecord,
  McpServerCategoryRecord,
  McpServerRecord,
  McpToolRecord,
} from '@sdkwork/mcp-app-sdk';

import { getMCPAppSdkClientWithSession } from '../sdk/mcpAppSdkClient';
import { unwrapSdkWorkPage } from '../sdk/sdkPage';

const catalogListParams = { pageSize: 200 } as const;

export async function fetchMarketplaceCatalog() {
  const client = getMCPAppSdkClientWithSession();
  const [categoryResponse, serverResponse] = await Promise.all([
    client.mcp.categories.list(catalogListParams),
    client.mcp.servers.list(catalogListParams),
  ]);
  return {
    categories: unwrapSdkWorkPage<McpServerCategoryRecord>(categoryResponse).items,
    servers: unwrapSdkWorkPage<McpServerRecord>(serverResponse).items,
  };
}

export async function fetchServerDetail(serverKey: string) {
  const client = getMCPAppSdkClientWithSession();
  const server = await client.mcp.servers.retrieve(serverKey);
  const serverId = String(server.id);
  const [tools, resources, prompts] = await Promise.all([
    client.mcp.servers.tools.list(serverId, catalogListParams),
    client.mcp.servers.resources.list(serverId, catalogListParams),
    client.mcp.servers.prompts.list(serverId, catalogListParams),
  ]);
  return {
    server,
    tools: unwrapSdkWorkPage<McpToolRecord>(tools).items,
    resources: unwrapSdkWorkPage<McpResourceRecord>(resources).items,
    prompts: unwrapSdkWorkPage<McpPromptRecord>(prompts).items,
  };
}
