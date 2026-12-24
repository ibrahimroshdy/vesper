/**
 * Settings' Agents: the keys an agent signs in with, over MCP (`/mcp`) or the command line. A key
 * may look, or look and change; it is shown once, in the sheet that made it, with the hub's MCP
 * address and the lines most agents take. Removing one signs its agent out.
 */
import { useMutation } from "@tanstack/react-query";
import { useState } from "react";
import { api, keys, queryClient, useAgentKeys, useCatalog } from "../api";
import { HubError } from "../api/client";
import type { AgentKey, NewAgentKey } from "../api/types";
import { AGENT_KEYS_MAX } from "../api/types";
import { agentConfig, agentWords, mcpAddress } from "../lib/agents";
import { errorMessage } from "../lib/errors";
import { docs, panelOrigin } from "../lib/where";
import { Plus } from "./icons";
import { Button } from "./ui/button";
import { useConfirm } from "./ui/confirm";
import { TextField } from "./ui/field";
import { List, Row } from "./ui/list";
import { Segmented } from "./ui/segmented";
import { Sheet } from "./ui/sheet";
import { ListSkeleton } from "./ui/skeleton";
import { EmptyState, ErrorState } from "./ui/states";
import { useToast } from "./ui/toast";

const refresh = () => void queryClient.invalidateQueries({ queryKey: keys.agents });

export function Agents() {
  const list = useAgentKeys();
  const confirm = useConfirm();
  const toast = useToast();
  const [adding, setAdding] = useState(false);
  if (list.isPending) return <ListSkeleton rows={1} />;
  if (list.isError) return <ErrorState error={list.error} onRetry={() => void list.refetch()} />;
  const full = list.data.length >= AGENT_KEYS_MAX;

  const remove = async (k: AgentKey) => {
    const ok = await confirm({
      title: `Remove ${k.name}?`,
      body: "Whatever uses this key can no longer reach the hub.",
      confirmLabel: "Remove",
      tone: "danger",
    });
    if (!ok) return;
    try {
      await api.removeAgentKey(k.id);
      toast.show(`Removed ${k.name}`);
      refresh();
    } catch (e) {
      toast.show(errorMessage(e), "error");
    }
  };

  return (
    <div className="grid gap-2.5">
      {list.data.length === 0 ? (
        <EmptyState>No agents yet. Add one to read and change your screens by asking.</EmptyState>
      ) : (
        <List label="Agents">
          {list.data.map((k) => (
            <Row
              key={k.id}
              title={k.name}
              subtitle={agentWords(k)}
              trailing={
                <Button variant="secondary" small aria-label={`Remove ${k.name}`} onClick={() => void remove(k)}>
                  Remove
                </Button>
              }
            />
          ))}
        </List>
      )}
      <div className="flex flex-wrap items-center gap-3">
        <Button icon={<Plus />} disabled={full} onClick={() => setAdding(true)}>
          Add agent
        </Button>
        {full && <span className="text-small text-mute">{AGENT_KEYS_MAX} keys, the most a hub keeps. Remove one to add another.</span>}
      </div>
      <p className="text-small text-mute">
        Agents connect over MCP or the command line. Every change they make is in History, with a way back.{" "}
        <a href={docs("agents/")} className="font-bold underline underline-offset-4">
          Agents
        </a>
      </p>
      {adding && <AddAgentSheet onClose={() => setAdding(false)} />}
    </div>
  );
}

type May = "change" | "look";

/** Name it, choose what it may do, then the key and where to use it. */
function AddAgentSheet({ onClose }: { onClose: () => void }) {
  const toast = useToast();
  const catalog = useCatalog();
  const [name, setName] = useState("");
  const [may, setMay] = useState<May>("change");
  const [err, setErr] = useState<string | null>(null);
  const [made, setMade] = useState<NewAgentKey | null>(null);
  const make = useMutation({
    mutationFn: () => api.addAgentKey({ name: name.trim(), canChange: may === "change" }),
    onSuccess: (k) => {
      setMade(k);
      refresh();
    },
    onError: (e) => (e instanceof HubError && e.key === "name" ? setErr(e.message) : toast.show(errorMessage(e), "error")),
  });
  const submit = () => {
    if (!name.trim()) return setErr("Give it a name, such as Desk agent.");
    make.mutate();
  };
  const code = "block select-all break-all whitespace-pre-wrap border-2 border-ink p-2.5 text-small text-ink";

  if (made) {
    const at = mcpAddress(panelOrigin(), catalog.data?.hub?.hubUrl);
    return (
      <Sheet
        open
        onClose={onClose}
        title={`${made.name} is added`}
        footer={
          <Button className="w-full" onClick={onClose}>
            Done
          </Button>
        }
      >
        <div className="grid gap-3">
          <div className="grid gap-1.5">
            <p className="text-small font-bold">Its key, shown this once</p>
            <code className={code}>{made.key}</code>
          </div>
          <div className="grid gap-1.5">
            <p className="text-small font-bold">MCP address</p>
            <code className={code}>{at}</code>
          </div>
          <div className="grid gap-1.5">
            <p className="text-small font-bold">Or both, for an agent's MCP settings</p>
            <code className={code}>{agentConfig(at, made.key)}</code>
          </div>
        </div>
      </Sheet>
    );
  }
  return (
    <Sheet
      open
      onClose={onClose}
      title="Add an agent"
      onSubmit={submit}
      footer={
        <Button type="submit" className="w-full" disabled={make.isPending}>
          Make its key
        </Button>
      }
    >
      <div className="grid gap-4">
        <TextField
          label="Name"
          value={name}
          maxLength={40}
          autoComplete="off"
          placeholder="Desk agent"
          error={err}
          onChange={(e) => {
            setName(e.target.value);
            setErr(null);
          }}
        />
        <Segmented<May>
          label="It may"
          stretch
          value={may}
          onChange={setMay}
          options={[
            { value: "change", label: "Look and change" },
            { value: "look", label: "Only look" },
          ]}
        />
        <p className="text-small text-mute">
          {may === "change"
            ? "It sees your screens, changes layouts, adds screens and sends messages. It deletes nothing."
            : "It sees your screens, layouts and history, and changes nothing."}
        </p>
      </div>
    </Sheet>
  );
}
