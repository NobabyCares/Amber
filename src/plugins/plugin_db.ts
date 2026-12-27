/** 与 Rust 侧 DbRequest 对应 */
export interface DbRequest {
  op: "select" | "insert" | "update" | "delete" | "count";
  table: string;
  where?: Array<{ field: string; op: string; value: unknown }>;
  data?: Record<string, unknown>;
  limit?: number;
  offset?: number;
  order_by?: string;
}

/** 与 Rust 侧 DbResponse 对应 */
export interface DbResponse {
  ok: boolean;
  rows?: Array<Record<string, unknown>>;
  count?: number;
  affected?: number;
  last_insert_id?: number;
  error?: string;
}

/** iframe → host */
export interface DbQueryMessage {
  type: "db_query";
  requestId: string;
  payload: DbRequest;
}

/** host → iframe */
export interface DbResultMessage {
  type: "db_result";
  requestId: string;
  payload: DbResponse;
}
