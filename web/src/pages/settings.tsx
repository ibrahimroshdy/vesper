/**
 * Settings: the panel's palette, the hub's calendars (the config file's read only, the panel's
 * added and changed here), its photo sources (read only), the keys its agents sign in with, signed-in
 * sessions (revoke), Export and
 * Import of every layout, snapshot and template as YAML, the password, About (the version, the
 * licence, where the screen's readings come from), sign out.
 */
import { useMutation } from "@tanstack/react-query";
import { useState } from "react";
import { useNavigate } from "react-router-dom";
import { api, invalidateLayouts, queryClient, useHubVersion, useSessions } from "../api";
import { HubError } from "../api/client";
import { About } from "../components/about";
import { Agents } from "../components/agents";
import { CalendarFeeds } from "../components/calendar-feeds";
import { PhotoSources } from "../components/photo-sources";
import { Button } from "../components/ui/button";
import { useConfirm } from "../components/ui/confirm";
import { List, Row } from "../components/ui/list";
import { Page, Section } from "../components/ui/page";
import { Segmented } from "../components/ui/segmented";
import { ListSkeleton } from "../components/ui/skeleton";
import { ErrorState } from "../components/ui/states";
import { useToast } from "../components/ui/toast";
import { errorMessage } from "../lib/errors";
import { hubVersion, when } from "../lib/format";
import { type ThemePref, useTheme } from "../lib/theme";
import { plural } from "../lib/utils";
import { docs } from "../lib/where";


/** The hub's version as a row: nothing while it loads. */
function SettingsVersion() {
  const v = useHubVersion();
  const words = hubVersion(v.data);
  return words ? <p className="text-body">Vesper {words}</p> : null;
}

/** "Firefox on a Mac", from a user agent, in words. Unknown parts are left out. */
export function deviceWords(ua: string): string {
  const browser = /Edg\//.test(ua)
    ? "Edge"
    : /Firefox\//.test(ua)
      ? "Firefox"
      : /Chrome\//.test(ua)
        ? "Chrome"
        : /Safari\//.test(ua)
          ? "Safari"
          : null;
  const os = /iPhone/.test(ua)
    ? "an iPhone"
    : /iPad/.test(ua)
      ? "an iPad"
      : /Android/.test(ua)
        ? "Android"
        : /Mac OS X/.test(ua)
          ? "a Mac"
          : /Windows/.test(ua)
            ? "Windows"
            : /Linux/.test(ua)
              ? "Linux"
              : null;
  if (browser && os) return `${browser} on ${os}`;
  return browser ?? os ?? "A browser";
}

export default function SettingsPage() {
  const [theme, setTheme] = useTheme();
  const sessions = useSessions();
  const toast = useToast();
  const confirm = useConfirm();
  const navigate = useNavigate();
  const [importing, setImporting] = useState(false);

  const revoke = useMutation({
    mutationFn: (id: number) => api.revokeSession(id),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ["sessions"] });
      toast.show("Signed out there");
    },
    onError: (e) => toast.show(errorMessage(e), "error"),
  });

  const exportYaml = async () => {
    try {
      // The hub's own name for it (vesper-export-DATE.yaml), never the nightly backup's.
      const { text, name } = await api.exportFile();
      const url = URL.createObjectURL(new Blob([text], { type: "application/yaml" }));
      const a = document.createElement("a");
      a.href = url;
      a.download = name;
      a.click();
      setTimeout(() => URL.revokeObjectURL(url), 1000);
    } catch (e) {
      toast.show(errorMessage(e), "error");
    }
  };

  const importYaml = async (f: File) => {
    const ok = await confirm({
      title: `Import ${f.name}?`,
      body: "Layouts, snapshots and templates with the same names are replaced, each as a new version. Nothing changes if any of them is invalid.",
      confirmLabel: "Import",
    });
    if (!ok) return;
    setImporting(true);
    try {
      const ans = await api.importYaml(await f.text());
      void invalidateLayouts();
      toast.show(
        ans.layouts + ans.snapshots + ans.templates === 0
          ? "Nothing to import: the hub already has all of it"
          : `Imported ${plural(ans.layouts, "layout")}, ${plural(ans.snapshots, "snapshot")} and ${plural(ans.templates, "template")}`,
      );
    } catch (e) {
      toast.show(e instanceof HubError && e.status === 413 ? "That file is too big to import." : errorMessage(e), "error");
    } finally {
      setImporting(false);
    }
  };

  // The file picker is made on the press and never sits hidden in the page.
  const pickFile = () => {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = ".yaml,.yml,application/yaml,text/yaml";
    input.onchange = () => {
      const f = input.files?.[0];
      if (f) void importYaml(f);
    };
    input.click();
  };

  const signOut = async () => {
    try {
      await api.logout();
    } catch (e) {
      // The session is the hub's: without it, "signed out" would not be so. A 401 means it already is.
      if (!(e instanceof HubError && e.status === 401)) {
        toast.show("Can't reach the hub, so you are still signed in here. Try again.", "error");
        return;
      }
    }
    queryClient.clear();
    navigate("/login", { replace: true });
  };

  return (
    <Page>
      <Section title="Panel colours" id="palette">
        <Segmented<ThemePref>
          label="Panel colours"
          stretch
          value={theme}
          onChange={setTheme}
          options={[
            { value: "system", label: "Like this device" },
            { value: "day", label: "Day" },
            { value: "night", label: "Night" },
          ]}
        />
        <p className="text-small text-mute">The screen's own palettes. This changes the panel only, never a screen.</p>
      </Section>

      <Section title="Calendars" id="calendars">
        <CalendarFeeds />
      </Section>

      <Section title="Photos" id="photos">
        <PhotoSources />
      </Section>

      <Section title="Agents" id="agents">
        <Agents />
      </Section>

      <Section title="Signed in" id="sessions">
        {sessions.isPending ? (
          <ListSkeleton rows={2} />
        ) : sessions.isError ? (
          <ErrorState error={sessions.error} onRetry={() => void sessions.refetch()} />
        ) : (
          <List label="Sessions">
            {sessions.data.map((s) => (
              <Row
                key={s.id}
                title={`${deviceWords(s.userAgent)}${s.current ? ", this one" : ""}`}
                subtitle={`Signed in ${when(s.createdAt)}, last seen ${when(s.lastSeenAt)}`}
                trailing={
                  s.current ? undefined : (
                    <Button variant="secondary" small onClick={() => revoke.mutate(s.id)}>
                      Sign out
                    </Button>
                  )
                }
              />
            ))}
          </List>
        )}
      </Section>

      <Section title="Export and import" id="export">
        <p className="text-body">Every layout, snapshot and template as one YAML file, the same shape as the nightly copy.</p>
        <div className="flex flex-wrap gap-2">
          <Button variant="secondary" onClick={() => void exportYaml()}>
            Export
          </Button>
          <Button variant="secondary" disabled={importing} onClick={pickFile}>
            {importing ? "Importing" : "Import"}
          </Button>
        </div>
      </Section>

      <Section title="Password" id="password">
        <p className="text-body">
          To change it, run <code className="font-bold">vesper password</code> where the hub runs; every browser then signs in again. A
          password set with VESPER_PASSWORD_HASH is changed there.{" "}
          <a href={docs("hub/sign-in/")} className="font-bold underline underline-offset-4">
            Sign-in
          </a>
        </p>
      </Section>

      <Section title="About" id="about">
        <SettingsVersion />
        <About />
      </Section>

      <div>
        <Button variant="danger" onClick={() => void signOut()}>
          Sign out
        </Button>
      </div>
    </Page>
  );
}
