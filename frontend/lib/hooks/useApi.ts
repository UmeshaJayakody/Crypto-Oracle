"use client";

import useSWR from "swr";
import { ApiError, getJson } from "../api";

/** Loads a route and keeps it fresh. The previous data stays on screen while new data loads. */
export function useApi<T>(path: string | null, refreshSeconds = 0) {
  return useSWR<T, ApiError>(path, getJson<T>, {
    refreshInterval: refreshSeconds * 1000,
    keepPreviousData: true,
    revalidateOnFocus: false,
    // "Not found" will not change by asking again; everything else may.
    shouldRetryOnError: (error: ApiError) => error.status !== 404 && error.status !== 400,
    errorRetryInterval: 5000,
  });
}
