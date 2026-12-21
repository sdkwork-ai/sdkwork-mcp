import type { SdkWorkCommandData } from './sdk-work-command-data';

export interface CategoriesMoveResponse {
  code: 0;
  data: unknown & SdkWorkCommandData;
  /** Server-owned request correlation id. */
  traceId: string;
}
