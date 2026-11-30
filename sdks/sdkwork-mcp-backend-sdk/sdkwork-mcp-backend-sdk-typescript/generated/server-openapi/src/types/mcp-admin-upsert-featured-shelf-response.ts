import type { FeaturedShelfAdminRecord } from './featured-shelf-admin-record';

export interface McpAdminUpsertFeaturedShelfResponse {
  code: 0;
  data: unknown & { item: FeaturedShelfAdminRecord; };
  /** Server-owned request correlation id. */
  traceId: string;
}
