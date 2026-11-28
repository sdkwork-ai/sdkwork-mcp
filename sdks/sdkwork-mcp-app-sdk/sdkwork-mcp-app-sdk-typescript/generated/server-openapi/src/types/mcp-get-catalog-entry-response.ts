import type { McpCatalogEntryRecord } from './mcp-catalog-entry-record';

export interface McpGetCatalogEntryResponse {
  code: 0;
  data: unknown & { item: McpCatalogEntryRecord; };
  /** Server-owned request correlation id. */
  traceId: string;
}
