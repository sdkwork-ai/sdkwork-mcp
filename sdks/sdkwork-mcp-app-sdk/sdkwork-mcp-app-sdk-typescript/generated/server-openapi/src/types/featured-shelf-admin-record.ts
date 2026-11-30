import type { FeaturedShelfItemRecord } from './featured-shelf-item-record';

export interface FeaturedShelfAdminRecord {
  id?: string;
  uuid?: string;
  /** Stable shelf handle, unique per scope. */
  shelfCode: string;
  /** The catalog this shelf curates; the MCP store serves `mcp`. */
  scope: 'mcp';
  /** `item` holds exactly one member; `collection` holds at least one. */
  kind: 'item' | 'collection';
  title: string;
  description?: string | null;
  titleLocales?: Record<string, string>;
  descriptionLocales?: Record<string, string>;
  artworkUrl?: string | null;
  sortOrder?: number;
  /** The shelf's members, in curation order. */
  items: FeaturedShelfItemRecord[];
  visibility: 'private' | 'organization' | 'tenant' | 'public';
  /** IAM role codes allowed to see this shelf. An empty list means every role. */
  allowedRoleCodes: string[];
}
