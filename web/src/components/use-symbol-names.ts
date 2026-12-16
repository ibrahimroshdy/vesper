/** Symbols by their plain names ("^GSPC" is "S&P 500"), from the curated catalogue (C6, empty words). */
import { useQuery } from "@tanstack/react-query";
import { useCallback } from "react";
import { api } from "../api";

export function useSymbolNames() {
  const all = useQuery({ queryKey: ["symbols", "", ""], queryFn: () => api.searchSymbol(""), staleTime: 600_000 });
  const data = all.data;
  return useCallback((s: string) => data?.find((x) => x.symbol === s)?.name ?? s, [data]);
}
