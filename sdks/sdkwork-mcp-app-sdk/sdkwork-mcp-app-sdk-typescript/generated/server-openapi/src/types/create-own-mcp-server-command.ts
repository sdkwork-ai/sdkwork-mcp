export interface CreateOwnMcpServerCommand {
  server_key: string;
  name: string;
  description?: string;
  transport: string;
  category_id?: string;
  category_code?: string;
  tags?: string[];
  icon_ref?: string;
  /** Catalog cover image: canonical sdkwork-drive node reference or an http(s) URL; omitted or empty means no cover. */
  cover_ref?: string;
  /** Screenshot references rendered like an app store gallery; at most eight. */
  screenshot_refs?: string[];
}
