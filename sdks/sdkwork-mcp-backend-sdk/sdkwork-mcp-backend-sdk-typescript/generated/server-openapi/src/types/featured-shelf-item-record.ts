export interface FeaturedShelfItemRecord {
  /** The owning catalog's key for the record: an MCP `serverKey`. */
  itemKey: string;
  /** Curation order inside the shelf; lower sorts first. */
  sortOrder: number;
  /** Whether a one-click collection install includes this member. */
  installWithCollection: boolean;
  /** Optional copy that overrides the record's own name on this shelf. */
  displayName?: string | null;
  /** Optional copy that overrides the record's own description on this shelf. */
  displayDescription?: string | null;
}
