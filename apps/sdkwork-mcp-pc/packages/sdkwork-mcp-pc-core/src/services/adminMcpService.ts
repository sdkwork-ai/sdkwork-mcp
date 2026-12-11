import type {
  AppendMcpInvocationCommand,
  CreateMcpServerCommand,
  FeaturedShelfAdminRecord,
  McpBulkSetStatusResult,
  McpConnectorRecord,
  McpInvocationRecord,
  McpServerCategoryRecord,
  McpServerRecord,
  MoveMcpServerCategoryCommand,
  SetMcpCategoriesStatusCommand,
  SetMcpServersStatusCommand,
  UpdateMcpServerCategoryCommand,
  UpdateMcpServerCommand,
  UpsertFeaturedShelfCommand,
  UpsertMcpConnectorCommand,
  UpsertMcpPromptCommand,
  UpsertMcpResourceCommand,
  UpsertMcpServerCategoryCommand,
  UpsertMcpToolCommand,
  UpdateVisibilityPolicyCommand,
  VisibilityPolicyRecord,
} from '@sdkwork/mcp-backend-sdk';

import type { MCPClients } from '../clients';
import { unwrapSdkWorkPage, type SdkWorkPage } from '../sdk/sdkPage';

const catalogListParams = { pageSize: 200 } as const;

/** Page a filterless admin read requests when the caller names none. */
const DEFAULT_ADMIN_LIST_PAGE_SIZE = 20;

/** Reads the tenant's role-restriction switch for the MCP catalog. */
export async function getAdminVisibilityPolicy(
  clients: MCPClients,
): Promise<VisibilityPolicyRecord> {
  return clients.backend.mcp.mcpAdmin.getVisibilityPolicy();
}

/** Flips the tenant's role-restriction switch with optimistic concurrency. */
export async function updateAdminVisibilityPolicy(
  clients: MCPClients,
  body: UpdateVisibilityPolicyCommand,
): Promise<VisibilityPolicyRecord> {
  return clients.backend.mcp.mcpAdmin.updateVisibilityPolicy(body);
}

/**
 * Catalog view filters accepted by the admin server list.
 *
 * The admin list applies the same `category_code` / `role_codes` filters as the
 * marketplace catalog, so the console and the catalog cannot disagree on what
 * a category or a role scope selects.
 */
export interface AdminServerListFilters {
  /** One registry category code; omit for every category. */
  categoryCode?: string;
  /** Comma-separated IAM role codes; omit for the all-data view. */
  roleCodes?: string;
  /** Free-text keyword matched by the backend. */
  q?: string;
  /**
   * Lifecycle narrowing for the admin inventory. Soft-deleted rows are never
   * listable, so `deleted` is excluded from the filter vocabulary.
   */
  lifecycleStatus?: Exclude<McpServerRecord['lifecycle_status'], 'deleted'>;
  /** 1-based page requested from the backend; defaults to page 1. */
  page?: number;
  /** Rows requested per page; defaults to 20. */
  pageSize?: number;
}

/**
 * Full admin taxonomy.
 *
 * The category tree is small and the admin page filters, nests and reorders it
 * client-side, so the service walks the backend pages (bounded) and returns
 * every row instead of a single default page.
 */
export async function listAdminCategories(clients: MCPClients) {
  const collected: McpServerCategoryRecord[] = [];
  for (let page = 1; page <= 10; page += 1) {
    const response = await clients.backend.mcp.mcpAdmin.listCategories({
      page,
      pageSize: 200,
    });
    const payload = unwrapSdkWorkPage<McpServerCategoryRecord>(response);
    collected.push(...payload.items);
    const total = Number.parseInt(String(payload.pageInfo?.totalItems ?? collected.length), 10);
    if (
      payload.items.length === 0 ||
      !Number.isFinite(total) ||
      collected.length >= total
    ) {
      break;
    }
  }
  return collected;
}

export async function upsertAdminCategory(
  clients: MCPClients,
  command: UpsertMcpServerCategoryCommand,
) {
  return clients.backend.mcp.mcpAdmin.upsertCategory(command);
}

export async function updateAdminCategory(
  clients: MCPClients,
  categoryCode: string,
  command: UpdateMcpServerCategoryCommand,
) {
  return clients.backend.mcp.mcpAdmin.updateCategory(categoryCode, command);
}

export async function moveAdminCategory(
  clients: MCPClients,
  categoryCode: string,
  direction: 'up' | 'down',
) {
  const command: MoveMcpServerCategoryCommand = { direction };
  return clients.backend.mcp.mcpAdmin.moveCategory(categoryCode, command);
}

/**
 * Admin server inventory, one backend page at a time.
 *
 * The console renders a pagination bar over `pageInfo` (`totalItems`,
 * `hasMore`), so this returns the whole page instead of only `items`: the
 * backend counts the filtered result set, and hiding `pageInfo` here would
 * force the page to page over a truncated list.
 */
export async function listAdminServers(
  clients: MCPClients,
  filters: AdminServerListFilters = {},
): Promise<SdkWorkPage<McpServerRecord>> {
  const response = await clients.backend.mcp.mcpAdmin.listServers({
    page: filters.page ?? 1,
    pageSize: filters.pageSize ?? DEFAULT_ADMIN_LIST_PAGE_SIZE,
    ...(filters.q === undefined ? {} : { q: filters.q }),
    ...(filters.categoryCode === undefined ? {} : { categoryCode: filters.categoryCode }),
    ...(filters.roleCodes === undefined ? {} : { roleCodes: filters.roleCodes }),
    ...(filters.lifecycleStatus === undefined
      ? {}
      : { lifecycleStatus: filters.lifecycleStatus }),
  });
  return unwrapSdkWorkPage<McpServerRecord>(response);
}

export async function createAdminServer(clients: MCPClients, command: CreateMcpServerCommand) {
  return clients.backend.mcp.mcpAdmin.createServer(command);
}

export async function updateAdminServer(
  clients: MCPClients,
  serverKey: string,
  command: UpdateMcpServerCommand,
) {
  return clients.backend.mcp.mcpAdmin.updateServer(serverKey, command);
}

export async function deleteAdminServer(clients: MCPClients, serverKey: string) {
  return clients.backend.mcp.mcpAdmin.deleteServer(serverKey);
}

/**
 * Tenant-wide bulk server enable/disable in one backend statement: `active`
 * enables every disabled server, `disabled` disables every active one,
 * optionally narrowed to one category. Drafts and archived rows never move.
 */
export async function setAdminServersStatus(
  clients: MCPClients,
  command: SetMcpServersStatusCommand,
): Promise<McpBulkSetStatusResult> {
  return clients.backend.mcp.mcpAdmin.setServersStatus(command);
}

/**
 * Tenant-wide bulk category enable/disable, scoped to the caller's tenant.
 */
export async function setAdminCategoriesStatus(
  clients: MCPClients,
  command: SetMcpCategoriesStatusCommand,
): Promise<McpBulkSetStatusResult> {
  return clients.backend.mcp.mcpAdmin.setCategoriesStatus(command);
}

export async function listAdminConnectors(clients: MCPClients, serverId: string) {
  const response = await clients.backend.mcp.mcpAdmin.listConnectors(serverId, catalogListParams);
  return unwrapSdkWorkPage<McpConnectorRecord>(response).items;
}

export async function upsertAdminConnector(
  clients: MCPClients,
  serverId: string,
  command: UpsertMcpConnectorCommand,
) {
  return clients.backend.mcp.mcpAdmin.upsertConnector(serverId, command);
}

export async function deleteAdminConnector(
  clients: MCPClients,
  serverId: string,
  connectorKey: string,
) {
  return clients.backend.mcp.mcpAdmin.deleteConnector(serverId, connectorKey);
}

export async function upsertAdminTool(
  clients: MCPClients,
  serverId: string,
  command: UpsertMcpToolCommand,
) {
  return clients.backend.mcp.mcpAdmin.upsertTool(serverId, command);
}

export async function deleteAdminTool(
  clients: MCPClients,
  serverId: string,
  toolKey: string,
) {
  return clients.backend.mcp.mcpAdmin.deleteTool(serverId, toolKey);
}

export async function upsertAdminResource(
  clients: MCPClients,
  serverId: string,
  command: UpsertMcpResourceCommand,
) {
  return clients.backend.mcp.mcpAdmin.upsertResource(serverId, command);
}

export async function deleteAdminResource(
  clients: MCPClients,
  serverId: string,
  resourceKey: string,
) {
  return clients.backend.mcp.mcpAdmin.deleteResource(serverId, resourceKey);
}

export async function upsertAdminPrompt(
  clients: MCPClients,
  serverId: string,
  command: UpsertMcpPromptCommand,
) {
  return clients.backend.mcp.mcpAdmin.upsertPrompt(serverId, command);
}

export async function deleteAdminPrompt(
  clients: MCPClients,
  serverId: string,
  promptKey: string,
) {
  return clients.backend.mcp.mcpAdmin.deletePrompt(serverId, promptKey);
}

export async function deleteAdminCategory(clients: MCPClients, categoryCode: string) {
  return clients.backend.mcp.mcpAdmin.deleteCategory(categoryCode);
}

export async function listAdminInvocations(clients: MCPClients) {
  const response = await clients.backend.mcp.mcpAdmin.listInvocations({ pageSize: 100 });
  return unwrapSdkWorkPage<McpInvocationRecord>(response).items;
}

export async function appendAdminInvocation(
  clients: MCPClients,
  command: AppendMcpInvocationCommand,
) {
  return clients.backend.mcp.mcpAdmin.appendInvocation(command);
}

/**
 * Curated MCP shelves, one backend page at a time, with the governance columns
 * the Admin table and drawer edit (`visibility`, `allowedRoleCodes`).
 */
export async function listAdminFeaturedShelves(
  clients: MCPClients,
  filters: { page?: number; pageSize?: number; q?: string } = {},
): Promise<SdkWorkPage<FeaturedShelfAdminRecord>> {
  const response = await clients.backend.mcp.mcpAdmin.listFeaturedShelves({
    scope: 'mcp',
    page: filters.page ?? 1,
    pageSize: filters.pageSize ?? DEFAULT_ADMIN_LIST_PAGE_SIZE,
    ...(filters.q === undefined ? {} : { q: filters.q }),
  });
  return unwrapSdkWorkPage<FeaturedShelfAdminRecord>(response);
}

/**
 * Place or replace one shelf with its whole member set.
 *
 * The backend replaces the member set, so this is the same request for a create
 * and an edit.
 */
export async function upsertAdminFeaturedShelf(
  clients: MCPClients,
  shelfCode: string,
  command: UpsertFeaturedShelfCommand,
): Promise<FeaturedShelfAdminRecord> {
  return clients.backend.mcp.mcpAdmin.upsertFeaturedShelf('mcp', shelfCode, command);
}

/** Remove one shelf and its members. A missing shelf is a no-op. */
export async function deleteAdminFeaturedShelf(
  clients: MCPClients,
  shelfCode: string,
): Promise<void> {
  return clients.backend.mcp.mcpAdmin.deleteFeaturedShelf('mcp', shelfCode);
}

/**
 * Member candidates for a shelf: the admin server registry, walked page by page
 * (bounded) so the picker offers every `serverKey` instead of one default page.
 */
export async function listAdminFeaturedServerCandidates(
  clients: MCPClients,
): Promise<McpServerRecord[]> {
  const collected: McpServerRecord[] = [];
  for (let page = 1; page <= 10; page += 1) {
    const response = await listAdminServers(clients, { page, pageSize: 200 });
    collected.push(...response.items);
    const total = Number.parseInt(String(response.pageInfo?.totalItems ?? collected.length), 10);
    if (response.items.length === 0 || !Number.isFinite(total) || collected.length >= total) {
      break;
    }
  }
  return collected;
}
