import { defineStore } from "pinia";
import { nodeApi, storeHouseApi } from "@/api";
import type { CreateNodeQuery, Node, ScanResult, StoreHouse } from "@/types";

export type NodeOrder = "name" | "create_time" | "-create_time";

interface LibraryState {
  storeHouses: StoreHouse[];
  nodes: Node[];
  loadingHouses: boolean;
  loadingNodes: boolean;
  keyword: string;
  storeHouseId: number | null;
  orderBy: NodeOrder;
  error: string;
}

export const useLibraryStore = defineStore("library", {
  state: (): LibraryState => ({
    storeHouses: [],
    nodes: [],
    loadingHouses: false,
    loadingNodes: false,
    keyword: "",
    storeHouseId: null,
    orderBy: "-create_time",
    error: "",
  }),

  actions: {
    async loadStoreHouses() {
      this.loadingHouses = true;
      try {
        this.storeHouses = await storeHouseApi.searchStoreHouse({
          limit: 200,
          order_by: "name",
        });
      } finally {
        this.loadingHouses = false;
      }
    },

    async loadNodes() {
      this.loadingNodes = true;
      this.error = "";
      try {
        this.nodes = await nodeApi.searchNodes({
          keyword: this.keyword.trim() || undefined,
          store_house_id: this.storeHouseId ?? undefined,
          order_by: this.orderBy,
          limit: 200,
        });
      } catch (e) {
        this.error = String(e);
        this.nodes = [];
      } finally {
        this.loadingNodes = false;
      }
    },

    async scanImport(q: CreateNodeQuery): Promise<ScanResult> {
      const result = await nodeApi.uploadNode(q);
      await Promise.all([this.loadStoreHouses(), this.loadNodes()]);
      return result;
    },
  },
});
