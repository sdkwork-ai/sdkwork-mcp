export interface McpServerCategoryRecord {
  id: string;
  uuid: string;
  category_code: string;
  name: string;
  description?: string | null;
  parent_id?: string;
  sort_order?: number;
  icon_ref?: string | null;
  /** Free-form taxonomy tags used for filtering and display. */
  tags?: string[];
  /** Free-form category attributes keyed by operator-defined names. */
  attributes?: Record<string, string>;
  lifecycle_status: 'draft' | 'active' | 'disabled' | 'archived' | 'deleted';
}
