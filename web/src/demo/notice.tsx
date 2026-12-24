/** Said once on arrival: this is a demo, and nothing in it is anyone's. */
import { useEffect } from "react";
import { useToast } from "../components/ui/toast";

export function DemoNotice() {
  const { show } = useToast();
  useEffect(() => {
    show("A demo with example data, in your browser. A reload starts it over.", "ok", { durationMs: 8_000 });
  }, [show]);
  return null;
}
