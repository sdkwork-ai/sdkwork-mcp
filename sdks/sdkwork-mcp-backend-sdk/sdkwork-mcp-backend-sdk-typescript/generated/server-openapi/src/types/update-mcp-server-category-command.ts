export interface UpdateMcpServerCategoryCommand {
  name?: string;
  description?: string | null;
  parent_id?: string;
  sort_order?: number;
  icon_ref?: string | null;
  tags?: string[];
  attributes?: Record<string, string>;
  lifecycle_status?: 'draft' | 'active' | 'disabled' | 'archived';
}
