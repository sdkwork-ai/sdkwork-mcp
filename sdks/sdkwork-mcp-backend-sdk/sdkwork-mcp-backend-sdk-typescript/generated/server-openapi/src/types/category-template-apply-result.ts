import type { McpServerCategoryRecord } from './mcp-server-category-record';

export interface CategoryTemplateApplyResult {
  templateCode: string;
  templateVersion: string;
  industryCode: string;
  createdCount: number;
  reusedCount: number;
  totalCount: number;
  items: McpServerCategoryRecord[];
}
