/**
 * A picture the hub draws on request (a preview, a version, a template), cached by what it shows:
 * the same draft is one request however often it is drawn. The previous picture stays up while
 * the next one comes, so an edit never flashes a blank box. `changed` is X-Vesper-Changed.
 */
import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { useEffect, useMemo } from "react";
import type { Rect } from "../api/types";

export interface Picture {
  url: string | null;
  changed: Rect[];
  failed: boolean;
  loading: boolean;
  /** Ask the hub again (after a failure). */
  retry: () => void;
}

export function usePicture(
  key: unknown[],
  fetcher: () => Promise<Blob | { blob: Blob; changed: Rect[] }>,
  enabled = true,
): Picture {
  const q = useQuery({
    queryKey: ["picture", ...key],
    queryFn: async () => {
      const r = await fetcher();
      return r instanceof Blob ? { blob: r, changed: [] as Rect[] } : r;
    },
    enabled,
    staleTime: Number.POSITIVE_INFINITY,
    gcTime: 120_000,
    placeholderData: keepPreviousData,
    retry: 1,
  });
  const blob = q.data?.blob;
  const url = useMemo(() => (blob ? URL.createObjectURL(blob) : null), [blob]);
  useEffect(() => () => void (url && URL.revokeObjectURL(url)), [url]);
  return {
    url,
    changed: q.data?.changed ?? [],
    failed: q.isError,
    loading: q.isPending && enabled,
    retry: () => void q.refetch(),
  };
}
