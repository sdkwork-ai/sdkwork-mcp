import type { McpServerCategoryRecord } from './mcp-server-category-record';

export interface CategoriesRetrieveResponse {
  code: 0;
  data: unknown & { item: McpServerCategoryRecord; };
  /** Server-owned request correlation id. */
  traceId: string;
}
