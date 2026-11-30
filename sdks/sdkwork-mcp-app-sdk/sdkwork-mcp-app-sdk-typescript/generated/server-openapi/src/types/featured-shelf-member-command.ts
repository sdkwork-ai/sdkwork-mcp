export interface FeaturedShelfMemberCommand {
  /** MCP `serverKey` of the curated member. */
  itemKey: string;
  sortOrder?: number;
  installWithCollection?: boolean;
  displayName?: string | null;
  displayDescription?: string | null;
}
