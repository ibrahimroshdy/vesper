import { useEffect, useState } from "react";

/** The value once it has held still for `ms`: search asks the hub once per pause, not per letter. */
export function useDebounced<T>(value: T, ms = 150): T {
  const [v, setV] = useState(value);
  useEffect(() => {
    const t = setTimeout(() => setV(value), ms);
    return () => clearTimeout(t);
  }, [value, ms]);
  return v;
}
