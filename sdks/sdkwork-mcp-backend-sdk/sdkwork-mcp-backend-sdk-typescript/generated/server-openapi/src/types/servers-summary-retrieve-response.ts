import type { McpServerSummary } from './mcp-server-summary';

export interface ServersSummaryRetrieveResponse {
  code: 0;
  data: unknown & McpServerSummary;
  /** Server-owned request correlation id. */
  traceId: string;
}
