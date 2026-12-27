// 对应后端 services/dto/query.rs
export interface Pagination {
  limit?: number;
  offset?: number;
  order_by?: string;
}

export interface BaseFilter {
  id?: number;
}

export interface NodeQuery extends BaseFilter, Pagination {
  name?: string;
  path?: string;
  file_type?: string;
  store_house_id?: number;
  keyword?: string;
  hidden?: boolean;
}

export interface TagQuery extends BaseFilter, Pagination {
  name?: string;
}

export interface StoreHouseQuery extends BaseFilter, Pagination {
  name?: string;
}

export interface NodeTagFilter {
  node_id?: number;
  tag_id?: number;
  tag_names?: string[];
  any_tag_names?: string[];
}

export interface NodeTagQuery extends NodeTagFilter, Pagination {}
