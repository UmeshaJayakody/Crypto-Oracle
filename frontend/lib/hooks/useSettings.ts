"use client";

import { useCallback } from "react";
import { putJson } from "../api";
import type { Settings } from "../engine-types";
import { useApi } from "./useApi";

/** The person's settings, shared by every page. `settings` is undefined until they are loaded. */
export function useSettings() {
  const { data: settings, error, mutate } = useApi<Settings>("/api/settings");

  const save = useCallback(
    async (changes: Partial<Settings>) => {
      if (!settings) return;
      const next = { ...settings, ...changes };
      // Shown at once, and undone if the engine refuses.
      await mutate(putJson("/api/settings", next), {
        optimisticData: next,
        rollbackOnError: true,
        revalidate: false,
      });
    },
    [settings, mutate],
  );

  return { settings, error, save };
}
