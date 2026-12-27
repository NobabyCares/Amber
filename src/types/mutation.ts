// 对应后端 services/dto/mutation.rs
export interface CreateNodeQuery {
  name: string;
  path: string[];
  file_type: string[];
  file_size: number;
}

export interface UpdateNodeTagsQuery {
  node_id: number;
  add_tags: string[];
  remove_tags: string[];
}

export interface UpdateTagNodesQuery {
  tag_id: number;
  add_node_ids: number[];
  remove_node_ids: number[];
}
