export interface McpServerSummary {
  /** All non-deleted servers matching the summary filters in the caller's tenant and organization scope, across every page. */
  total: string;
  /** Matching servers whose lifecycle_status is active. */
  active: string;
  /** Matching servers whose lifecycle_status is disabled. */
  disabled: string;
}
