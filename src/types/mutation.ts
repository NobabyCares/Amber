// 对应 Rust 后端各 service 的写操作入参

export interface CreateNodeQuery {
  name: string;
  path: string[];
  file_type: string[];
  file_size: number;
}

export interface InsertNoteQuery {
  name: string;
  path: string;
  author: string;
}

/** 给某个标签增删一批 identity（node.id / note.id） */
export interface UpdateTagIdentities {
  tag_id: number;
  add_identity_ids: number[];
  remove_identity_ids: number[];
}

/** 给某个 identity 增删一批标签 */
export interface UpdateIdentityTags {
  identity_id: number;
  add_tag_ids: number[];
  remove_tag_ids: number[];
}
