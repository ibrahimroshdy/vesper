/** The words and lines of Settings' Agents. */
import type { AgentKey } from "../api/types";
import { when } from "./format";

/** "Looks and changes, last used 5 min ago". */
export function agentWords(k: AgentKey): string {
  const may = k.canChange ? "Looks and changes" : "Only looks";
  return `${may}, ${k.lastUsedAt ? `last used ${when(k.lastUsedAt)}` : "not used yet"}`;
}

/**
 * Where agents reach the hub: its network address when it knows it (`VESPER_HUB_URL`), as an
 * agent's machine may not have the panel's name, else this panel's own.
 */
export function mcpAddress(origin: string, hubUrl: string | null | undefined): string {
  return `${(hubUrl?.trim() || origin).replace(/\/+$/, "")}/mcp`;
}

/** The shape most agents read their MCP servers in. */
export function agentConfig(address: string, key: string): string {
  return JSON.stringify(
    { mcpServers: { vesper: { type: "http", url: address, headers: { Authorization: `Bearer ${key}` } } } },
    null,
    2,
  );
}
