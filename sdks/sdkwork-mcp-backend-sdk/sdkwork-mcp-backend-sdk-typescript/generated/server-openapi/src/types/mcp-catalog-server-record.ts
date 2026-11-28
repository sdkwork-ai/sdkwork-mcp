export interface McpCatalogServerRecord {
  server_key: string;
  server_name: string;
  /** Remote endpoint; absent for a `stdio` mount. */
  url?: string | null;
  transport: string;
  /** Launch command of a `stdio` mount, from `command_ref`; absent for a remote mount. */
  command?: string | null;
  /** Launch arguments of a `stdio` mount passed through verbatim from `args_json`; an empty array for a remote mount. */
  args?: unknown[];
  /** Static headers passed through verbatim from `headers_json`. */
  headers: Record<string, unknown>;
  /** Static environment passed through verbatim from `env_json`. */
  env: Record<string, unknown>;
  oauth_resource?: string | null;
  oauth_token_env?: string | null;
  /** Credential bindings passed through verbatim from `credential_bindings_json`. */
  credential_bindings: Record<string, unknown>;
  /** Header credential bindings passed through verbatim from `header_credential_bindings_json`. */
  header_credential_bindings: Record<string, unknown>;
  sort_order: number;
}
