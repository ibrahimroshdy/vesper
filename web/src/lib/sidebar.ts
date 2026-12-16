/**
 * The desktop sidebar's fold, remembered per device. The pre-paint script in index.html sets
 * `data-sidebar` before the first frame (the rail below 1024 px when nothing is stored).
 */
import { useCallback, useEffect, useState } from "react";

const KEY = "vesper-sidebar";

export function useSidebarFold(): { rail: boolean; toggle: () => void } {
  const [rail, setRail] = useState(
    () => typeof document !== "undefined" && document.documentElement.dataset.sidebar === "rail",
  );
  useEffect(() => {
    document.documentElement.dataset.sidebar = rail ? "rail" : "full";
  }, [rail]);
  const toggle = useCallback(() => {
    setRail((r) => {
      try {
        localStorage.setItem(KEY, r ? "full" : "rail");
      } catch {
        /* private mode: this visit only */
      }
      return !r;
    });
  }, []);
  return { rail, toggle };
}
