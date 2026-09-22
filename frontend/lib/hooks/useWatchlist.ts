"use client";

import { useCallback } from "react";
import { putJson } from "../api";
import { useApi } from "./useApi";

export function useWatchlist() {
  const { data: ids, mutate } = useApi<string[]>("/api/watchlist");

  const toggle = useCallback(
    async (id: string) => {
      if (!ids) return;
      const next = ids.includes(id) ? ids.filter((x) => x !== id) : [...ids, id];
      await mutate(putJson("/api/watchlist", next), {
        optimisticData: next,
        rollbackOnError: true,
        revalidate: false,
      });
    },
    [ids, mutate],
  );

  return { ids: ids ?? [], toggle };
}
