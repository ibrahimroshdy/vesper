/**
 * The one place layout decisions read screen size: phone below 768 px, or a phone on its
 * side (TREK's PHONE_QUERY: short and touch), else tablet and desktop.
 */
import { useEffect, useState } from "react";

export const PHONE_QUERY = "(max-width: 767px), (max-height: 500px) and (pointer: coarse)";

const phoneNow = () =>
  typeof window !== "undefined" && window.matchMedia?.(PHONE_QUERY).matches === true;

export function useIsPhone(): boolean {
  const [phone, setPhone] = useState(phoneNow);
  useEffect(() => {
    const mq = window.matchMedia(PHONE_QUERY);
    const on = () => setPhone(mq.matches);
    on();
    mq.addEventListener("change", on);
    return () => mq.removeEventListener("change", on);
  }, []);
  return phone;
}

export const DESK_QUERY = "(min-width: 1024px)";

/** A browser wide enough for the three-pane editor (spec B2b, from 1024 px). */
export function useIsDesk(): boolean {
  const [desk, setDesk] = useState(() => typeof window !== "undefined" && window.matchMedia?.(DESK_QUERY).matches === true);
  useEffect(() => {
    const mq = window.matchMedia(DESK_QUERY);
    const on = () => setDesk(mq.matches);
    on();
    mq.addEventListener("change", on);
    return () => mq.removeEventListener("change", on);
  }, []);
  return desk;
}
