import type { FeaturedShelfAdminRecord } from './featured-shelf-admin-record';
import type { PageInfo } from './page-info';

export interface McpAdminListFeaturedShelvesResponse {
  code: 0;
  data: unknown & { items: FeaturedShelfAdminRecord[]; pageInfo: PageInfo; };
  /** Server-owned request correlation id. */
  traceId: string;
}
