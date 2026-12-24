/**
 * Sign in: the Vesper mark on paper, a password with a show toggle, one plain error. A new hub has
 * no password yet, and the same form takes its first one. Afterwards
 * the owner goes back to `next` when it is a page on this panel (`safeNext`), so a claim link
 * scanned while signed out still opens the claim sheet with its code.
 */
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useNavigate, useSearchParams } from "react-router-dom";
import { api, queryClient } from "../api";
import { HubError } from "../api/client";
import { PASSWORD_MIN } from "../api/types";
import { Mark } from "../components/brand";
import { Button } from "../components/ui/button";
import { TextField } from "../components/ui/field";
import { errorMessage } from "../lib/errors";
import { safeNext } from "../lib/next";

export default function LoginPage() {
  const [password, setPassword] = useState("");
  const [show, setShow] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [params] = useSearchParams();
  const navigate = useNavigate();
  const to = safeNext(params.get("next"));
  const has = useQuery({ queryKey: ["password"], queryFn: () => api.hasPassword(), retry: 1 });
  const first = has.data === false;

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      await (first ? api.firstPassword(password) : api.login(password));
      queryClient.setQueryData(["password"], true);
      queryClient.setQueryData(["me"], true);
      navigate(to, { replace: true });
    } catch (err) {
      // A refused password is a 401 with the hub's own words, not "your session ended".
      setError(err instanceof HubError && err.status === 401 ? err.message : errorMessage(err));
      // Someone else was first: this is the sign-in after all.
      if (first && err instanceof HubError && err.status === 409) queryClient.setQueryData(["password"], true);
    } finally {
      setBusy(false);
    }
  };

  if (has.isPending) return null;
  return (
    <main className="flex min-h-[100dvh] items-center justify-center bg-paper px-4 py-10">
      <form onSubmit={submit} className="grid w-full max-w-sm gap-6">
        <div className="grid justify-items-start gap-3">
          <span className="flex h-16 w-16 items-center justify-center bg-black text-yellow">
            <Mark size={44} />
          </span>
          <h1 className="text-display font-black">Vesper</h1>
          <p className="text-body text-mute">
            {first ? "Choose a password for this hub. You sign in with it from now on." : "Sign in to change your screens."}
          </p>
        </div>
        <TextField
          label="Password"
          type={show ? "text" : "password"}
          autoComplete={first ? "new-password" : "current-password"}
          value={password}
          onChange={(e) => setPassword(e.target.value)}
          error={error}
          hint={first ? `${PASSWORD_MIN} characters or more.` : undefined}
          autoFocus
          trailing={
            <Button variant="secondary" onClick={() => setShow((s) => !s)} aria-pressed={show}>
              {show ? "Hide" : "Show"}
            </Button>
          }
        />
        <Button type="submit" disabled={busy || !password}>
          {first ? "Set password" : busy ? "Signing in" : "Sign in"}
        </Button>
      </form>
    </main>
  );
}
