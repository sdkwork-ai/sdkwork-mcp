import type { VisibilityPolicyRecord } from './visibility-policy-record';

export interface McpAdminUpdateVisibilityPolicyResponse {
  code: 0;
  data: unknown & { item: VisibilityPolicyRecord; };
  /** Server-owned request correlation id. */
  traceId: string;
}
