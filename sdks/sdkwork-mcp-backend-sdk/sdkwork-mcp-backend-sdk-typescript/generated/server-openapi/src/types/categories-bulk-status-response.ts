import type { McpBulkSetStatusResult } from './mcp-bulk-set-status-result';

export interface CategoriesBulkStatusResponse {
  code: 0;
  data: unknown & McpBulkSetStatusResult;
  /** Server-owned request correlation id. */
  traceId: string;
}
