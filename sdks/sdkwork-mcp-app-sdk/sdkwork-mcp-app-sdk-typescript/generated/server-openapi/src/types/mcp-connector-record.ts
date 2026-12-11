export interface McpConnectorRecord {
  id: string;
  uuid: string;
  server_id: string;
  connector_key: string;
  transport: string;
  publish_status: string;
  lifecycle_status: 'draft' | 'active' | 'disabled' | 'archived' | 'deleted';
  endpoint_url?: string | null;
}
