import type { McpCatalogPromptRecord } from './mcp-catalog-prompt-record';
import type { McpCatalogServerRecord } from './mcp-catalog-server-record';

export interface McpCatalogEntryRecord {
  id: string;
  uuid: string;
  tenant_id?: string;
  organization_id?: string;
  /** Stable marketplace key, unique inside the tenant. */
  entry_key: string;
  name: string;
  /** Connector vendor; empty when the entry is first-party. */
  vendor?: string;
  /** Shared category code from the `ai_mcp_server_category` registry. */
  category_code?: string | null;
  /** Display name of `category_code` resolved from that registry. */
  category_name?: string | null;
  /** Canonical sdkwork-drive node reference. */
  icon_ref?: string | null;
  homepage?: string | null;
  summary?: string | null;
  description?: string | null;
  tags?: string[];
  /** Auth requirements passed through verbatim from `auth_json`; the client validates the shape it knows. */
  auth?: Record<string, unknown>;
  /** Prompt variable definitions passed through verbatim from `prompt_variables_json`. */
  prompt_variables?: Record<string, unknown>[];
  featured?: boolean;
  /** Whether the entry is part of the published marketplace catalog. */
  published: boolean;
  sort_order?: number;
  lifecycle_status: 'draft' | 'active' | 'disabled' | 'archived' | 'deleted';
  version?: string;
  created_at?: string;
  updated_at?: string;
  created_by?: string;
  updated_by?: string;
  /** MCP server mounts of this entry, ordered by `sort_order, server_key`. */
  servers: McpCatalogServerRecord[];
  /** Guided prompts of this entry, ordered by `sort_order, prompt_key`. */
  prompts: McpCatalogPromptRecord[];
}
