export interface McpCatalogPromptRecord {
  prompt_key: string;
  /** Server mount the prompt targets; absent when it targets the entry itself. */
  server_key?: string | null;
  title: string;
  text: string;
  sort_order: number;
}
