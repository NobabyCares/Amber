import { invoke } from "@tauri-apps/api/core";
import type { StoreHouse } from "../types";
import type { StoreHouseQuery } from "../types";

/** 对应 search_store_house(q: StoreHouseQuery) */
export const searchStoreHouse = (q: StoreHouseQuery) =>
  invoke<StoreHouse[]>("search_store_house", { q });
