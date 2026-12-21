import type { McpPromptRecord } from './mcp-prompt-record';

export interface ServersPromptsRetrieveResponse {
  code: 0;
  data: unknown & { item: McpPromptRecord; };
  /** Server-owned request correlation id. */
  traceId: string;
}
