import { backendApiPath } from './paths';
import type { ApiRequestOptions, HttpClient } from '../http/client';

import type { AppendMcpInvocationCommand, ApplyCategoryTemplateCommand, ApplyDataTemplateCommand, CategoryTemplateApplyResult, CategoryTemplateCatalog, CreateMcpServerCommand, DataTemplateApplyResult, DataTemplateCatalog, FeaturedShelfAdminRecord, McpBulkSetStatusResult, McpConnectorRecord, McpInvocationRecord, McpPromptRecord, McpResourceRecord, McpServerCategoryRecord, McpServerRecord, McpServerSummary, McpToolRecord, MoveMcpServerCategoryCommand, PageInfo, PublicMarketPublicationRecord, SdkWorkCommandData, SetMcpCategoriesStatusCommand, SetMcpServersStatusCommand, UpdateMcpServerCategoryCommand, UpdateMcpServerCommand, UpdateVisibilityPolicyCommand, UpsertFeaturedShelfCommand, UpsertMcpConnectorCommand, UpsertMcpPromptCommand, UpsertMcpResourceCommand, UpsertMcpServerCategoryCommand, UpsertMcpToolCommand, VisibilityPolicyRecord } from '../types';


export interface McpFeaturedShelvesPublicListParams {
  page?: number;
  pageSize?: number;
  cursor?: string;
  q?: string;
  scope?: 'mcp';
}

export class McpFeaturedShelvesPublicApi {
  private client: HttpClient;

  constructor(client: HttpClient) {
    this.client = client;
  }


/** MCP featuredShelves.public.list */
  async list(params?: McpFeaturedShelvesPublicListParams, requestOptions?: ApiRequestOptions): Promise<{ items: FeaturedShelfAdminRecord[]; pageInfo: PageInfo; }> {
    const query = buildQueryString([
      { name: 'page', value: params?.page, style: 'form', explode: true, allowReserved: false },
      { name: 'page_size', value: params?.pageSize, style: 'form', explode: true, allowReserved: false },
      { name: 'cursor', value: params?.cursor, style: 'form', explode: true, allowReserved: false },
      { name: 'q', value: params?.q, style: 'form', explode: true, allowReserved: false },
      { name: 'scope', value: params?.scope, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<{ items: FeaturedShelfAdminRecord[]; pageInfo: PageInfo; }>(appendQueryString(backendApiPath(`/mcp/featured_shelves/public`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'page' });
  }

/** MCP featuredShelves.public.import */
  async import(shelfCode: string, requestOptions?: ApiRequestOptions): Promise<FeaturedShelfAdminRecord> {
    return this.client.request<FeaturedShelfAdminRecord>(backendApiPath(`/mcp/featured_shelves/public/${serializePathParameter(shelfCode, { name: 'shelfCode', style: 'simple', explode: false })}/import`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, sdkworkUnwrapKind: 'item' });
  }
}

export interface McpFeaturedShelvesListParams {
  page?: number;
  pageSize?: number;
  cursor?: string;
  q?: string;
  scope?: 'mcp';
}

export class McpFeaturedShelvesApi {
  private client: HttpClient;
  public readonly public: McpFeaturedShelvesPublicApi;

  constructor(client: HttpClient) {
    this.client = client;
    this.public = new McpFeaturedShelvesPublicApi(client);
  }


/** MCP featuredShelves.list */
  async list(params?: McpFeaturedShelvesListParams, requestOptions?: ApiRequestOptions): Promise<{ items: FeaturedShelfAdminRecord[]; pageInfo: PageInfo; }> {
    const query = buildQueryString([
      { name: 'page', value: params?.page, style: 'form', explode: true, allowReserved: false },
      { name: 'page_size', value: params?.pageSize, style: 'form', explode: true, allowReserved: false },
      { name: 'cursor', value: params?.cursor, style: 'form', explode: true, allowReserved: false },
      { name: 'q', value: params?.q, style: 'form', explode: true, allowReserved: false },
      { name: 'scope', value: params?.scope, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<{ items: FeaturedShelfAdminRecord[]; pageInfo: PageInfo; }>(appendQueryString(backendApiPath(`/mcp/featured_shelves`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'page' });
  }

/** MCP featuredShelves.update */
  async update(scope: 'mcp', shelfCode: string, body: UpsertFeaturedShelfCommand, requestOptions?: ApiRequestOptions): Promise<FeaturedShelfAdminRecord> {
    return this.client.request<FeaturedShelfAdminRecord>(backendApiPath(`/mcp/featured_shelves/${serializePathParameter(scope, { name: 'scope', style: 'simple', explode: false })}/${serializePathParameter(shelfCode, { name: 'shelfCode', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'PUT' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }

/** MCP featuredShelves.delete */
  async delete(scope: 'mcp', shelfCode: string, requestOptions?: ApiRequestOptions): Promise<void> {
    return this.client.request<void>(backendApiPath(`/mcp/featured_shelves/${serializePathParameter(scope, { name: 'scope', style: 'simple', explode: false })}/${serializePathParameter(shelfCode, { name: 'shelfCode', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'DELETE' as any });
  }
}

export class McpVisibilityPolicyApi {
  private client: HttpClient;

  constructor(client: HttpClient) {
    this.client = client;
  }


/** MCP visibilityPolicy.retrieve */
  async retrieve(requestOptions?: ApiRequestOptions): Promise<VisibilityPolicyRecord> {
    return this.client.request<VisibilityPolicyRecord>(backendApiPath(`/mcp/visibility_policy`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'item' });
  }

/** MCP visibilityPolicy.update */
  async update(body: UpdateVisibilityPolicyCommand, requestOptions?: ApiRequestOptions): Promise<VisibilityPolicyRecord> {
    return this.client.request<VisibilityPolicyRecord>(backendApiPath(`/mcp/visibility_policy`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'PUT' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }
}

export interface McpInvocationsListParams {
  page?: number;
  pageSize?: number;
  cursor?: string;
  q?: string;
  serverId?: string;
}

export class McpInvocationsApi {
  private client: HttpClient;

  constructor(client: HttpClient) {
    this.client = client;
  }


/** MCP invocations.list */
  async list(params?: McpInvocationsListParams, requestOptions?: ApiRequestOptions): Promise<{ items: McpInvocationRecord[]; pageInfo: PageInfo; }> {
    const query = buildQueryString([
      { name: 'page', value: params?.page, style: 'form', explode: true, allowReserved: false },
      { name: 'page_size', value: params?.pageSize, style: 'form', explode: true, allowReserved: false },
      { name: 'cursor', value: params?.cursor, style: 'form', explode: true, allowReserved: false },
      { name: 'q', value: params?.q, style: 'form', explode: true, allowReserved: false },
      { name: 'server_id', value: params?.serverId, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<{ items: McpInvocationRecord[]; pageInfo: PageInfo; }>(appendQueryString(backendApiPath(`/mcp/invocations`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'page' });
  }

/** MCP invocations.create */
  async create(body: AppendMcpInvocationCommand, requestOptions?: ApiRequestOptions): Promise<McpInvocationRecord> {
    return this.client.request<McpInvocationRecord>(backendApiPath(`/mcp/invocations`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }
}

export interface McpServersPromptsListParams {
  page?: number;
  pageSize?: number;
  cursor?: string;
  q?: string;
  includeDisabled?: boolean;
}

export class McpServersPromptsApi {
  private client: HttpClient;

  constructor(client: HttpClient) {
    this.client = client;
  }


/** MCP servers.prompts.list */
  async list(serverId: string, params?: McpServersPromptsListParams, requestOptions?: ApiRequestOptions): Promise<{ items: McpPromptRecord[]; pageInfo: PageInfo; }> {
    const query = buildQueryString([
      { name: 'page', value: params?.page, style: 'form', explode: true, allowReserved: false },
      { name: 'page_size', value: params?.pageSize, style: 'form', explode: true, allowReserved: false },
      { name: 'cursor', value: params?.cursor, style: 'form', explode: true, allowReserved: false },
      { name: 'q', value: params?.q, style: 'form', explode: true, allowReserved: false },
      { name: 'include_disabled', value: params?.includeDisabled, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<{ items: McpPromptRecord[]; pageInfo: PageInfo; }>(appendQueryString(backendApiPath(`/mcp/servers/${serializePathParameter(serverId, { name: 'serverId', style: 'simple', explode: false })}/prompts`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'page' });
  }

/** MCP servers.prompts.create */
  async create(serverId: string, body: UpsertMcpPromptCommand, requestOptions?: ApiRequestOptions): Promise<McpPromptRecord> {
    return this.client.request<McpPromptRecord>(backendApiPath(`/mcp/servers/${serializePathParameter(serverId, { name: 'serverId', style: 'simple', explode: false })}/prompts`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }

/** MCP servers.prompts.retrieve */
  async retrieve(serverId: string, promptKey: string, requestOptions?: ApiRequestOptions): Promise<McpPromptRecord> {
    return this.client.request<McpPromptRecord>(backendApiPath(`/mcp/servers/${serializePathParameter(serverId, { name: 'serverId', style: 'simple', explode: false })}/prompts/${serializePathParameter(promptKey, { name: 'promptKey', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'item' });
  }

/** MCP servers.prompts.delete */
  async delete(serverId: string, promptKey: string, requestOptions?: ApiRequestOptions): Promise<void> {
    return this.client.request<void>(backendApiPath(`/mcp/servers/${serializePathParameter(serverId, { name: 'serverId', style: 'simple', explode: false })}/prompts/${serializePathParameter(promptKey, { name: 'promptKey', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'DELETE' as any });
  }
}

export interface McpServersResourcesListParams {
  page?: number;
  pageSize?: number;
  cursor?: string;
  q?: string;
  includeDisabled?: boolean;
}

export class McpServersResourcesApi {
  private client: HttpClient;

  constructor(client: HttpClient) {
    this.client = client;
  }


/** MCP servers.resources.list */
  async list(serverId: string, params?: McpServersResourcesListParams, requestOptions?: ApiRequestOptions): Promise<{ items: McpResourceRecord[]; pageInfo: PageInfo; }> {
    const query = buildQueryString([
      { name: 'page', value: params?.page, style: 'form', explode: true, allowReserved: false },
      { name: 'page_size', value: params?.pageSize, style: 'form', explode: true, allowReserved: false },
      { name: 'cursor', value: params?.cursor, style: 'form', explode: true, allowReserved: false },
      { name: 'q', value: params?.q, style: 'form', explode: true, allowReserved: false },
      { name: 'include_disabled', value: params?.includeDisabled, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<{ items: McpResourceRecord[]; pageInfo: PageInfo; }>(appendQueryString(backendApiPath(`/mcp/servers/${serializePathParameter(serverId, { name: 'serverId', style: 'simple', explode: false })}/resources`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'page' });
  }

/** MCP servers.resources.create */
  async create(serverId: string, body: UpsertMcpResourceCommand, requestOptions?: ApiRequestOptions): Promise<McpResourceRecord> {
    return this.client.request<McpResourceRecord>(backendApiPath(`/mcp/servers/${serializePathParameter(serverId, { name: 'serverId', style: 'simple', explode: false })}/resources`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }

/** MCP servers.resources.retrieve */
  async retrieve(serverId: string, resourceKey: string, requestOptions?: ApiRequestOptions): Promise<McpResourceRecord> {
    return this.client.request<McpResourceRecord>(backendApiPath(`/mcp/servers/${serializePathParameter(serverId, { name: 'serverId', style: 'simple', explode: false })}/resources/${serializePathParameter(resourceKey, { name: 'resourceKey', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'item' });
  }

/** MCP servers.resources.delete */
  async delete(serverId: string, resourceKey: string, requestOptions?: ApiRequestOptions): Promise<void> {
    return this.client.request<void>(backendApiPath(`/mcp/servers/${serializePathParameter(serverId, { name: 'serverId', style: 'simple', explode: false })}/resources/${serializePathParameter(resourceKey, { name: 'resourceKey', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'DELETE' as any });
  }
}

export interface McpServersToolsListParams {
  page?: number;
  pageSize?: number;
  cursor?: string;
  q?: string;
  includeDisabled?: boolean;
}

export class McpServersToolsApi {
  private client: HttpClient;

  constructor(client: HttpClient) {
    this.client = client;
  }


/** MCP servers.tools.list */
  async list(serverId: string, params?: McpServersToolsListParams, requestOptions?: ApiRequestOptions): Promise<{ items: McpToolRecord[]; pageInfo: PageInfo; }> {
    const query = buildQueryString([
      { name: 'page', value: params?.page, style: 'form', explode: true, allowReserved: false },
      { name: 'page_size', value: params?.pageSize, style: 'form', explode: true, allowReserved: false },
      { name: 'cursor', value: params?.cursor, style: 'form', explode: true, allowReserved: false },
      { name: 'q', value: params?.q, style: 'form', explode: true, allowReserved: false },
      { name: 'include_disabled', value: params?.includeDisabled, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<{ items: McpToolRecord[]; pageInfo: PageInfo; }>(appendQueryString(backendApiPath(`/mcp/servers/${serializePathParameter(serverId, { name: 'serverId', style: 'simple', explode: false })}/tools`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'page' });
  }

/** MCP servers.tools.create */
  async create(serverId: string, body: UpsertMcpToolCommand, requestOptions?: ApiRequestOptions): Promise<McpToolRecord> {
    return this.client.request<McpToolRecord>(backendApiPath(`/mcp/servers/${serializePathParameter(serverId, { name: 'serverId', style: 'simple', explode: false })}/tools`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }

/** MCP servers.tools.retrieve */
  async retrieve(serverId: string, toolKey: string, requestOptions?: ApiRequestOptions): Promise<McpToolRecord> {
    return this.client.request<McpToolRecord>(backendApiPath(`/mcp/servers/${serializePathParameter(serverId, { name: 'serverId', style: 'simple', explode: false })}/tools/${serializePathParameter(toolKey, { name: 'toolKey', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'item' });
  }

/** MCP servers.tools.delete */
  async delete(serverId: string, toolKey: string, requestOptions?: ApiRequestOptions): Promise<void> {
    return this.client.request<void>(backendApiPath(`/mcp/servers/${serializePathParameter(serverId, { name: 'serverId', style: 'simple', explode: false })}/tools/${serializePathParameter(toolKey, { name: 'toolKey', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'DELETE' as any });
  }
}

export interface McpServersConnectorsListParams {
  page?: number;
  pageSize?: number;
  cursor?: string;
  q?: string;
}

export class McpServersConnectorsApi {
  private client: HttpClient;

  constructor(client: HttpClient) {
    this.client = client;
  }


/** MCP servers.connectors.list */
  async list(serverId: string, params?: McpServersConnectorsListParams, requestOptions?: ApiRequestOptions): Promise<{ items: McpConnectorRecord[]; pageInfo: PageInfo; }> {
    const query = buildQueryString([
      { name: 'page', value: params?.page, style: 'form', explode: true, allowReserved: false },
      { name: 'page_size', value: params?.pageSize, style: 'form', explode: true, allowReserved: false },
      { name: 'cursor', value: params?.cursor, style: 'form', explode: true, allowReserved: false },
      { name: 'q', value: params?.q, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<{ items: McpConnectorRecord[]; pageInfo: PageInfo; }>(appendQueryString(backendApiPath(`/mcp/servers/${serializePathParameter(serverId, { name: 'serverId', style: 'simple', explode: false })}/connectors`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'page' });
  }

/** MCP servers.connectors.create */
  async create(serverId: string, body: UpsertMcpConnectorCommand, requestOptions?: ApiRequestOptions): Promise<McpConnectorRecord> {
    return this.client.request<McpConnectorRecord>(backendApiPath(`/mcp/servers/${serializePathParameter(serverId, { name: 'serverId', style: 'simple', explode: false })}/connectors`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }

/** MCP servers.connectors.retrieve */
  async retrieve(serverId: string, connectorKey: string, requestOptions?: ApiRequestOptions): Promise<McpConnectorRecord> {
    return this.client.request<McpConnectorRecord>(backendApiPath(`/mcp/servers/${serializePathParameter(serverId, { name: 'serverId', style: 'simple', explode: false })}/connectors/${serializePathParameter(connectorKey, { name: 'connectorKey', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'item' });
  }

/** MCP servers.connectors.delete */
  async delete(serverId: string, connectorKey: string, requestOptions?: ApiRequestOptions): Promise<void> {
    return this.client.request<void>(backendApiPath(`/mcp/servers/${serializePathParameter(serverId, { name: 'serverId', style: 'simple', explode: false })}/connectors/${serializePathParameter(connectorKey, { name: 'connectorKey', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'DELETE' as any });
  }
}

export interface McpServersSummaryRetrieveParams {
  q?: string;
  categoryCode?: string;
  roleCodes?: string;
  lifecycleStatus?: 'draft' | 'active' | 'disabled' | 'archived';
}

export class McpServersSummaryApi {
  private client: HttpClient;

  constructor(client: HttpClient) {
    this.client = client;
  }


/** MCP servers.summary.retrieve */
  async retrieve(params?: McpServersSummaryRetrieveParams, requestOptions?: ApiRequestOptions): Promise<McpServerSummary> {
    const query = buildQueryString([
      { name: 'q', value: params?.q, style: 'form', explode: true, allowReserved: false },
      { name: 'category_code', value: params?.categoryCode, style: 'form', explode: true, allowReserved: false },
      { name: 'role_codes', value: params?.roleCodes, style: 'form', explode: true, allowReserved: false },
      { name: 'lifecycle_status', value: params?.lifecycleStatus, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<McpServerSummary>(appendQueryString(backendApiPath(`/mcp/servers/summary`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'data' });
  }
}

export interface McpServersPublicPublicationsListParams {
  page?: number;
  pageSize?: number;
  cursor?: string;
  q?: string;
}

export class McpServersPublicPublicationsApi {
  private client: HttpClient;

  constructor(client: HttpClient) {
    this.client = client;
  }


/** MCP servers.public.publications.list */
  async list(params?: McpServersPublicPublicationsListParams, requestOptions?: ApiRequestOptions): Promise<{ items: PublicMarketPublicationRecord[]; pageInfo: PageInfo; }> {
    const query = buildQueryString([
      { name: 'page', value: params?.page, style: 'form', explode: true, allowReserved: false },
      { name: 'page_size', value: params?.pageSize, style: 'form', explode: true, allowReserved: false },
      { name: 'cursor', value: params?.cursor, style: 'form', explode: true, allowReserved: false },
      { name: 'q', value: params?.q, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<{ items: PublicMarketPublicationRecord[]; pageInfo: PageInfo; }>(appendQueryString(backendApiPath(`/mcp/servers/public/publications`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'page' });
  }
}

export interface McpServersPublicListParams {
  page?: number;
  pageSize?: number;
  cursor?: string;
  q?: string;
  categoryCode?: string;
  roleCodes?: string;
}

export class McpServersPublicApi {
  private client: HttpClient;
  public readonly publications: McpServersPublicPublicationsApi;

  constructor(client: HttpClient) {
    this.client = client;
    this.publications = new McpServersPublicPublicationsApi(client);
  }


/** MCP servers.public.list */
  async list(params?: McpServersPublicListParams, requestOptions?: ApiRequestOptions): Promise<{ items: McpServerRecord[]; pageInfo: PageInfo; }> {
    const query = buildQueryString([
      { name: 'page', value: params?.page, style: 'form', explode: true, allowReserved: false },
      { name: 'page_size', value: params?.pageSize, style: 'form', explode: true, allowReserved: false },
      { name: 'cursor', value: params?.cursor, style: 'form', explode: true, allowReserved: false },
      { name: 'q', value: params?.q, style: 'form', explode: true, allowReserved: false },
      { name: 'category_code', value: params?.categoryCode, style: 'form', explode: true, allowReserved: false },
      { name: 'role_codes', value: params?.roleCodes, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<{ items: McpServerRecord[]; pageInfo: PageInfo; }>(appendQueryString(backendApiPath(`/mcp/servers/public`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'page' });
  }

/** MCP servers.public.import */
  async import(serverKey: string, requestOptions?: ApiRequestOptions): Promise<McpServerRecord> {
    return this.client.request<McpServerRecord>(backendApiPath(`/mcp/servers/public/${serializePathParameter(serverKey, { name: 'serverKey', style: 'simple', explode: false })}/import`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, sdkworkUnwrapKind: 'item' });
  }

/** MCP servers.public.publish */
  async publish(serverKey: string, requestOptions?: ApiRequestOptions): Promise<PublicMarketPublicationRecord> {
    return this.client.request<PublicMarketPublicationRecord>(backendApiPath(`/mcp/servers/public/${serializePathParameter(serverKey, { name: 'serverKey', style: 'simple', explode: false })}/publish`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, sdkworkUnwrapKind: 'item' });
  }

/** MCP servers.public.unpublish */
  async unpublish(serverKey: string, requestOptions?: ApiRequestOptions): Promise<SdkWorkCommandData> {
    return this.client.request<SdkWorkCommandData>(backendApiPath(`/mcp/servers/public/${serializePathParameter(serverKey, { name: 'serverKey', style: 'simple', explode: false })}/unpublish`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, sdkworkUnwrapKind: 'command' });
  }
}

export class McpServersTemplatesApi {
  private client: HttpClient;

  constructor(client: HttpClient) {
    this.client = client;
  }


/** MCP servers.templates.retrieve */
  async retrieve(requestOptions?: ApiRequestOptions): Promise<DataTemplateCatalog> {
    return this.client.request<DataTemplateCatalog>(backendApiPath(`/mcp/server_templates`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'item' });
  }

/** MCP servers.templates.apply */
  async apply(templateCode: string, body: ApplyDataTemplateCommand, requestOptions?: ApiRequestOptions): Promise<DataTemplateApplyResult> {
    return this.client.request<DataTemplateApplyResult>(backendApiPath(`/mcp/server_templates/${serializePathParameter(templateCode, { name: 'templateCode', style: 'simple', explode: false })}/apply`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }
}

export interface McpServersListParams {
  page?: number;
  pageSize?: number;
  cursor?: string;
  q?: string;
  categoryCode?: string;
  roleCodes?: string;
  lifecycleStatus?: 'draft' | 'active' | 'disabled' | 'archived';
}

export class McpServersApi {
  private client: HttpClient;
  public readonly templates: McpServersTemplatesApi;
  public readonly public: McpServersPublicApi;
  public readonly summary: McpServersSummaryApi;
  public readonly connectors: McpServersConnectorsApi;
  public readonly tools: McpServersToolsApi;
  public readonly resources: McpServersResourcesApi;
  public readonly prompts: McpServersPromptsApi;

  constructor(client: HttpClient) {
    this.client = client;
    this.templates = new McpServersTemplatesApi(client);
    this.public = new McpServersPublicApi(client);
    this.summary = new McpServersSummaryApi(client);
    this.connectors = new McpServersConnectorsApi(client);
    this.tools = new McpServersToolsApi(client);
    this.resources = new McpServersResourcesApi(client);
    this.prompts = new McpServersPromptsApi(client);
  }


/** MCP servers.list */
  async list(params?: McpServersListParams, requestOptions?: ApiRequestOptions): Promise<{ items: McpServerRecord[]; pageInfo: PageInfo; }> {
    const query = buildQueryString([
      { name: 'page', value: params?.page, style: 'form', explode: true, allowReserved: false },
      { name: 'page_size', value: params?.pageSize, style: 'form', explode: true, allowReserved: false },
      { name: 'cursor', value: params?.cursor, style: 'form', explode: true, allowReserved: false },
      { name: 'q', value: params?.q, style: 'form', explode: true, allowReserved: false },
      { name: 'category_code', value: params?.categoryCode, style: 'form', explode: true, allowReserved: false },
      { name: 'role_codes', value: params?.roleCodes, style: 'form', explode: true, allowReserved: false },
      { name: 'lifecycle_status', value: params?.lifecycleStatus, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<{ items: McpServerRecord[]; pageInfo: PageInfo; }>(appendQueryString(backendApiPath(`/mcp/servers`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'page' });
  }

/** MCP servers.create */
  async create(body: CreateMcpServerCommand, requestOptions?: ApiRequestOptions): Promise<McpServerRecord> {
    return this.client.request<McpServerRecord>(backendApiPath(`/mcp/servers`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }

/** MCP servers.update */
  async update(serverKey: string, body: UpdateMcpServerCommand, requestOptions?: ApiRequestOptions): Promise<McpServerRecord> {
    return this.client.request<McpServerRecord>(backendApiPath(`/mcp/servers/${serializePathParameter(serverKey, { name: 'serverKey', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'PUT' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }

/** MCP servers.delete */
  async delete(serverKey: string, requestOptions?: ApiRequestOptions): Promise<void> {
    return this.client.request<void>(backendApiPath(`/mcp/servers/${serializePathParameter(serverKey, { name: 'serverKey', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'DELETE' as any });
  }

/** MCP servers.bulkStatus */
  async bulkStatus(body: SetMcpServersStatusCommand, requestOptions?: ApiRequestOptions): Promise<McpBulkSetStatusResult> {
    return this.client.request<McpBulkSetStatusResult>(backendApiPath(`/mcp/servers/bulk_status`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'data' });
  }
}

export class McpCategoriesTemplatesApi {
  private client: HttpClient;

  constructor(client: HttpClient) {
    this.client = client;
  }


/** MCP categories.templates.retrieve */
  async retrieve(requestOptions?: ApiRequestOptions): Promise<CategoryTemplateCatalog> {
    return this.client.request<CategoryTemplateCatalog>(backendApiPath(`/mcp/categories/templates`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'item' });
  }

/** MCP categories.templates.apply */
  async apply(templateCode: string, body: ApplyCategoryTemplateCommand, requestOptions?: ApiRequestOptions): Promise<CategoryTemplateApplyResult> {
    return this.client.request<CategoryTemplateApplyResult>(backendApiPath(`/mcp/categories/templates/${serializePathParameter(templateCode, { name: 'templateCode', style: 'simple', explode: false })}/apply`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }
}

export interface McpCategoriesPublicListParams {
  page?: number;
  pageSize?: number;
  cursor?: string;
  q?: string;
  lifecycleStatus?: 'draft' | 'active' | 'disabled' | 'archived';
}

export class McpCategoriesPublicApi {
  private client: HttpClient;

  constructor(client: HttpClient) {
    this.client = client;
  }


/** MCP categories.public.list */
  async list(params?: McpCategoriesPublicListParams, requestOptions?: ApiRequestOptions): Promise<{ items: McpServerCategoryRecord[]; pageInfo: PageInfo; }> {
    const query = buildQueryString([
      { name: 'page', value: params?.page, style: 'form', explode: true, allowReserved: false },
      { name: 'page_size', value: params?.pageSize, style: 'form', explode: true, allowReserved: false },
      { name: 'cursor', value: params?.cursor, style: 'form', explode: true, allowReserved: false },
      { name: 'q', value: params?.q, style: 'form', explode: true, allowReserved: false },
      { name: 'lifecycle_status', value: params?.lifecycleStatus, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<{ items: McpServerCategoryRecord[]; pageInfo: PageInfo; }>(appendQueryString(backendApiPath(`/mcp/categories/public`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'page' });
  }

/** MCP categories.public.import */
  async import(categoryCode: string, requestOptions?: ApiRequestOptions): Promise<McpServerCategoryRecord> {
    return this.client.request<McpServerCategoryRecord>(backendApiPath(`/mcp/categories/public/${serializePathParameter(categoryCode, { name: 'categoryCode', style: 'simple', explode: false })}/import`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, sdkworkUnwrapKind: 'item' });
  }
}

export interface McpCategoriesListParams {
  page?: number;
  pageSize?: number;
  cursor?: string;
  q?: string;
  lifecycleStatus?: 'draft' | 'active' | 'disabled' | 'archived';
}

export class McpCategoriesApi {
  private client: HttpClient;
  public readonly public: McpCategoriesPublicApi;
  public readonly templates: McpCategoriesTemplatesApi;

  constructor(client: HttpClient) {
    this.client = client;
    this.public = new McpCategoriesPublicApi(client);
    this.templates = new McpCategoriesTemplatesApi(client);
  }


/** MCP categories.list */
  async list(params?: McpCategoriesListParams, requestOptions?: ApiRequestOptions): Promise<{ items: McpServerCategoryRecord[]; pageInfo: PageInfo; }> {
    const query = buildQueryString([
      { name: 'page', value: params?.page, style: 'form', explode: true, allowReserved: false },
      { name: 'page_size', value: params?.pageSize, style: 'form', explode: true, allowReserved: false },
      { name: 'cursor', value: params?.cursor, style: 'form', explode: true, allowReserved: false },
      { name: 'q', value: params?.q, style: 'form', explode: true, allowReserved: false },
      { name: 'lifecycle_status', value: params?.lifecycleStatus, style: 'form', explode: true, allowReserved: false },
    ]);
    return this.client.request<{ items: McpServerCategoryRecord[]; pageInfo: PageInfo; }>(appendQueryString(backendApiPath(`/mcp/categories`), query), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'page' });
  }

/** MCP categories.create */
  async create(body: UpsertMcpServerCategoryCommand, requestOptions?: ApiRequestOptions): Promise<McpServerCategoryRecord> {
    return this.client.request<McpServerCategoryRecord>(backendApiPath(`/mcp/categories`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }

/** MCP categories.retrieve */
  async retrieve(categoryCode: string, requestOptions?: ApiRequestOptions): Promise<McpServerCategoryRecord> {
    return this.client.request<McpServerCategoryRecord>(backendApiPath(`/mcp/categories/${serializePathParameter(categoryCode, { name: 'categoryCode', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'GET' as any, sdkworkUnwrapKind: 'item' });
  }

/** MCP categories.update */
  async update(categoryCode: string, body: UpdateMcpServerCategoryCommand, requestOptions?: ApiRequestOptions): Promise<McpServerCategoryRecord> {
    return this.client.request<McpServerCategoryRecord>(backendApiPath(`/mcp/categories/${serializePathParameter(categoryCode, { name: 'categoryCode', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'PATCH' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'item' });
  }

/** MCP categories.delete */
  async delete(categoryCode: string, requestOptions?: ApiRequestOptions): Promise<void> {
    return this.client.request<void>(backendApiPath(`/mcp/categories/${serializePathParameter(categoryCode, { name: 'categoryCode', style: 'simple', explode: false })}`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'DELETE' as any });
  }

/** MCP categories.move */
  async move(categoryCode: string, body: MoveMcpServerCategoryCommand, requestOptions?: ApiRequestOptions): Promise<SdkWorkCommandData> {
    return this.client.request<SdkWorkCommandData>(backendApiPath(`/mcp/categories/${serializePathParameter(categoryCode, { name: 'categoryCode', style: 'simple', explode: false })}/move`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'command' });
  }

/** MCP categories.bulkStatus */
  async bulkStatus(body: SetMcpCategoriesStatusCommand, requestOptions?: ApiRequestOptions): Promise<McpBulkSetStatusResult> {
    return this.client.request<McpBulkSetStatusResult>(backendApiPath(`/mcp/categories/bulk_status`), { ...(requestOptions?.signal !== undefined ? { signal: requestOptions.signal } : {}), ...(requestOptions?.timeout !== undefined ? { timeout: requestOptions.timeout } : {}), method: 'POST' as any, body, contentType: 'application/json', sdkworkUnwrapKind: 'data' });
  }
}

export class McpApi {
  public readonly categories: McpCategoriesApi;
  public readonly servers: McpServersApi;
  public readonly invocations: McpInvocationsApi;
  public readonly visibilityPolicy: McpVisibilityPolicyApi;
  public readonly featuredShelves: McpFeaturedShelvesApi;

  constructor(client: HttpClient) {
    this.categories = new McpCategoriesApi(client);
    this.servers = new McpServersApi(client);
    this.invocations = new McpInvocationsApi(client);
    this.visibilityPolicy = new McpVisibilityPolicyApi(client);
    this.featuredShelves = new McpFeaturedShelvesApi(client);
  }

}

export function createMcpApi(client: HttpClient): McpApi {
  return new McpApi(client);
}

function appendQueryString(path: string, rawQueryString: string): string {
  const query = rawQueryString.replace(/^\?+/, '');
  if (!query) {
    return path;
  }
  return path.includes('?') ? `${path}&${query}` : `${path}?${query}`;
}

interface PathParameterSpec {
  name: string;
  style: string;
  explode: boolean;
}

function serializePathParameter(value: unknown, spec: PathParameterSpec): string {
  if (value === undefined || value === null) {
    return '';
  }

  const style = spec.style || 'simple';
  if (Array.isArray(value)) {
    return serializePathArray(spec.name, value, style, spec.explode);
  }
  if (typeof value === 'object') {
    return serializePathObject(spec.name, value as Record<string, unknown>, style, spec.explode);
  }
  return pathPrefix(spec.name, style, false) + encodePathValue(serializePathPrimitive(value));
}

function serializePathArray(name: string, values: unknown[], style: string, explode: boolean): string {
  const serialized = values
    .filter((item) => item !== undefined && item !== null)
    .map((item) => encodePathValue(serializePathPrimitive(item)));
  if (serialized.length === 0) {
    return pathPrefix(name, style, false);
  }
  if (style === 'matrix') {
    return explode
      ? serialized.map((item) => `;${name}=${item}`).join('')
      : `;${name}=${serialized.join(',')}`;
  }
  return pathPrefix(name, style, false) + serialized.join(explode ? '.' : ',');
}

function serializePathObject(name: string, value: Record<string, unknown>, style: string, explode: boolean): string {
  const entries = Object.entries(value).filter(([, entryValue]) => entryValue !== undefined && entryValue !== null);
  if (entries.length === 0) {
    return pathPrefix(name, style, true);
  }
  if (style === 'matrix') {
    return explode
      ? entries.map(([key, entryValue]) => `;${encodePathValue(key)}=${encodePathValue(serializePathPrimitive(entryValue))}`).join('')
      : `;${name}=${entries.flatMap(([key, entryValue]) => [encodePathValue(key), encodePathValue(serializePathPrimitive(entryValue))]).join(',')}`;
  }
  const serialized = explode
    ? entries.map(([key, entryValue]) => `${encodePathValue(key)}=${encodePathValue(serializePathPrimitive(entryValue))}`).join(style === 'label' ? '.' : ',')
    : entries.flatMap(([key, entryValue]) => [encodePathValue(key), encodePathValue(serializePathPrimitive(entryValue))]).join(',');
  return pathPrefix(name, style, true) + serialized;
}

function pathPrefix(name: string, style: string, _objectValue: boolean): string {
  if (style === 'label') return '.';
  if (style === 'matrix') return `;${name}`;
  return '';
}

function encodePathValue(value: string): string {
  return encodeURIComponent(value);
}

function serializePathPrimitive(value: unknown): string {
  if (value instanceof Date) {
    return value.toISOString();
  }
  if (typeof value === 'object') {
    return JSON.stringify(value);
  }
  return String(value);
}
interface QueryParameterSpec {
  name: string;
  value: unknown;
  style: string;
  explode: boolean;
  allowReserved: boolean;
  contentType?: string;
}

function buildQueryString(parameters: QueryParameterSpec[]): string {
  const pairs: string[] = [];
  for (const parameter of parameters) {
    appendSerializedParameter(pairs, parameter);
  }
  return pairs.join('&');
}

function appendSerializedParameter(pairs: string[], parameter: QueryParameterSpec): void {
  if (parameter.value === undefined || parameter.value === null) {
    return;
  }

  if (parameter.contentType) {
    pairs.push(`${encodeQueryComponent(parameter.name)}=${encodeQueryValue(JSON.stringify(parameter.value), parameter.allowReserved)}`);
    return;
  }

  const style = parameter.style || 'form';
  if (style === 'deepObject') {
    appendDeepObjectParameter(pairs, parameter.name, parameter.value, parameter.allowReserved);
    return;
  }

  if (Array.isArray(parameter.value)) {
    appendArrayParameter(pairs, parameter.name, parameter.value, style, parameter.explode, parameter.allowReserved);
    return;
  }

  if (typeof parameter.value === 'object') {
    appendObjectParameter(pairs, parameter.name, parameter.value as Record<string, unknown>, style, parameter.explode, parameter.allowReserved);
    return;
  }

  pairs.push(`${encodeQueryComponent(parameter.name)}=${encodeQueryValue(serializePrimitive(parameter.value), parameter.allowReserved)}`);
}

function appendArrayParameter(
  pairs: string[],
  name: string,
  value: unknown[],
  style: string,
  explode: boolean,
  allowReserved: boolean,
): void {
  const values = value
    .filter((item) => item !== undefined && item !== null)
    .map((item) => serializePrimitive(item));
  if (values.length === 0) {
    return;
  }

  if (style === 'form' && explode) {
    for (const item of values) {
      pairs.push(`${encodeQueryComponent(name)}=${encodeQueryValue(item, allowReserved)}`);
    }
    return;
  }

  pairs.push(`${encodeQueryComponent(name)}=${encodeQueryValue(values.join(','), allowReserved)}`);
}

function appendObjectParameter(
  pairs: string[],
  name: string,
  value: Record<string, unknown>,
  style: string,
  explode: boolean,
  allowReserved: boolean,
): void {
  const entries = Object.entries(value).filter(([, entryValue]) => entryValue !== undefined && entryValue !== null);
  if (entries.length === 0) {
    return;
  }

  if (style === 'form' && explode) {
    for (const [key, entryValue] of entries) {
      pairs.push(`${encodeQueryComponent(key)}=${encodeQueryValue(serializePrimitive(entryValue), allowReserved)}`);
    }
    return;
  }

  const serialized = entries.flatMap(([key, entryValue]) => [key, serializePrimitive(entryValue)]).join(',');
  pairs.push(`${encodeQueryComponent(name)}=${encodeQueryValue(serialized, allowReserved)}`);
}

function appendDeepObjectParameter(
  pairs: string[],
  name: string,
  value: unknown,
  allowReserved: boolean,
): void {
  if (!value || typeof value !== 'object' || Array.isArray(value)) {
    pairs.push(`${encodeQueryComponent(name)}=${encodeQueryValue(serializePrimitive(value), allowReserved)}`);
    return;
  }

  for (const [key, entryValue] of Object.entries(value as Record<string, unknown>)) {
    if (entryValue === undefined || entryValue === null) {
      continue;
    }
    pairs.push(`${encodeQueryComponent(`${name}[${key}]`)}=${encodeQueryValue(serializePrimitive(entryValue), allowReserved)}`);
  }
}

function serializePrimitive(value: unknown): string {
  if (value instanceof Date) {
    return value.toISOString();
  }
  if (typeof value === 'object') {
    return JSON.stringify(value);
  }
  return String(value);
}

function encodeQueryComponent(value: string): string {
  return encodeURIComponent(value);
}

function encodeQueryValue(value: string, allowReserved: boolean): string {
  const encoded = encodeURIComponent(value);
  if (!allowReserved) {
    return encoded;
  }
  return encoded.replace(/%3A/gi, ':')
    .replace(/%2F/gi, '/')
    .replace(/%3F/gi, '?')
    .replace(/%23/gi, '#')
    .replace(/%5B/gi, '[')
    .replace(/%5D/gi, ']')
    .replace(/%40/gi, '@')
    .replace(/%21/gi, '!')
    .replace(/%24/gi, '$')
    .replace(/%26/gi, '&')
    .replace(/%27/gi, "'")
    .replace(/%28/gi, '(')
    .replace(/%29/gi, ')')
    .replace(/%2A/gi, '*')
    .replace(/%2B/gi, '+')
    .replace(/%2C/gi, ',')
    .replace(/%3B/gi, ';')
    .replace(/%3D/gi, '=');
}
