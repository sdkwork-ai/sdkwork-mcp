import type { McpConnectorRecord } from './mcp-connector-record';

export interface ServersConnectorsCreateResponse201 {
  code: 0;
  data: unknown & { item: McpConnectorRecord; };
  /** Server-owned request correlation id. */
  traceId: string;
}
