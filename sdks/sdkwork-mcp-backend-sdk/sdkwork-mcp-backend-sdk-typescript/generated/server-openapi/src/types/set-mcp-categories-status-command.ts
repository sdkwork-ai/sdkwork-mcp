export interface SetMcpCategoriesStatusCommand {
  /** Target status for every category of the caller's tenant; `active` enables every disabled category, `disabled` disables every active one. */
  lifecycle_status: 'active' | 'disabled';
}
