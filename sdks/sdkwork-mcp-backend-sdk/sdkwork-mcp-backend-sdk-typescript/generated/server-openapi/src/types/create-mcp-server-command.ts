export interface CreateMcpServerCommand {
  server_key: string;
  name: string;
  description?: string;
  transport: string;
  visibility?: string;
  category_id?: string;
  category_code?: string;
  tags?: string[];
  /** IAM role codes allowed to see and use this server. An empty list means every role (the default). */
  allowed_role_codes?: string[];
  icon_ref?: string;
  /** Catalog cover image: canonical sdkwork-drive node reference or an http(s) URL; omitted or empty means no cover. */
  cover_ref?: string;
  /** Screenshot references rendered like an app store gallery; at most eight. */
  screenshot_refs?: string[];
}
