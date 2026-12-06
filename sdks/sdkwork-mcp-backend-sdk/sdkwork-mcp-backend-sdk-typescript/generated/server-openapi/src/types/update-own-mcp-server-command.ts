export interface UpdateOwnMcpServerCommand {
  name?: string;
  description?: string;
  transport?: string;
  category_id?: string;
  category_code?: string;
  tags?: string[];
  icon_ref?: string;
  /** Omitted leaves the stored cover unchanged; an empty string clears it. */
  cover_ref?: string;
  /** Full replacement gallery: omitted leaves the screenshots unchanged; an empty array clears them. */
  screenshot_refs?: string[];
}
