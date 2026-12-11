export interface SetMcpServersStatusCommand {
  /** Target status: `active` enables every disabled server of the tenant, `disabled` disables every active one. The source status is derived from the target; drafts and archived rows never move. */
  lifecycle_status: 'active' | 'disabled';
  /** Optional category narrowing; omitted flips the whole tenant. */
  category_code?: string;
}
