import type { FeaturedShelfAdminRecord } from './featured-shelf-admin-record';

export interface FeaturedShelvesPublicImportResponse {
  code: 0;
  data: unknown & { item: FeaturedShelfAdminRecord; };
  /** Server-owned request correlation id. */
  traceId: string;
}
