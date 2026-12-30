// 对应 Rust 后端各 service 的 Query 结构（分页字段扁平传递）

export interface Pagination {
  limit?: number;
  offset?: number;
  order_by?: string;
}

export interface NodeQuery extends Pagination {
  id?: number;
  name?: string;
  path?: string;
  file_type?: string;
  store_house_id?: number;
  keyword?: string;
  hidden?: boolean;
}

export interface TagQuery extends Pagination {
  id?: number;
  name?: string;
}

export interface StoreHouseQuery extends Pagination {
  id?: number;
  name?: string;
}

export interface NoteQuery extends Pagination {
  id?: number;
  name?: string;
  author?: string;
  path?: string;
}

/** get_tags 入参：某个 identity（node.id 或 note.id）的标签 */
export interface IdentityTagQuery extends Pagination {
  identity_id: number;
}

/** get_identity 入参：某个 tag 下的实体 */
export interface IdentityQuery extends Pagination {
  tag_id: number;
  /** 为空 = 全部已注册类型（node、note） */
  types?: string[];
}
