import { invoke } from "@tauri-apps/api/core";
import type { StoreHouse } from "../types/entity";
import type { StoreHouseQuery } from "../types/query";

/** 对应 search_store_house(q: StoreHouseQuery) */
export const searchStoreHouse = (q: StoreHouseQuery) =>
  invoke<StoreHouse[]>("search_store_house", { q });
