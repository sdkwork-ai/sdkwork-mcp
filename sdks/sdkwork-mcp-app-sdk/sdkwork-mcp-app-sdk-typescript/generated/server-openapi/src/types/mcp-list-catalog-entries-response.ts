import type { McpCatalogEntryRecord } from './mcp-catalog-entry-record';
import type { PageInfo } from './page-info';

export interface McpListCatalogEntriesResponse {
  code: 0;
  data: unknown & { items: McpCatalogEntryRecord[]; pageInfo: PageInfo; };
  /** Server-owned request correlation id. */
  traceId: string;
}
