/** "A new version is ready" with Reload beside it. Stays until acted on or dismissed. */
import { useEffect } from "react";
import { applyUpdate, useUpdateReady } from "../lib/sw";
import { useToast } from "./ui/toast";

export function UpdatePrompt() {
  const ready = useUpdateReady();
  const toast = useToast();
  useEffect(() => {
    if (ready) toast.show("A new version is ready", "ok", { sticky: true, action: { label: "Reload", onClick: applyUpdate } });
  }, [ready, toast]);
  return null;
}
