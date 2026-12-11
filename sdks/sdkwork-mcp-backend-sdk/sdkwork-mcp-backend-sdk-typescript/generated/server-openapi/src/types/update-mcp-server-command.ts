export interface UpdateMcpServerCommand {
  name?: string;
  description?: string;
  transport?: string;
  visibility?: string;
  category_id?: string;
  category_code?: string;
  tags?: string[];
  /** Full replacement role-code list. Omitted leaves the assignment unchanged; an empty list means every role. */
  allowed_role_codes?: string[];
  icon_ref?: string;
  /** Omitted leaves the stored cover unchanged; an empty string clears it. */
  cover_ref?: string;
  /** Full replacement gallery: omitted leaves the screenshots unchanged; an empty array clears them. */
  screenshot_refs?: string[];
  lifecycle_status?: 'draft' | 'active' | 'disabled' | 'archived';
}
