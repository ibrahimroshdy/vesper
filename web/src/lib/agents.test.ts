import { describe, expect, it } from "vitest";
import { agentConfig, agentWords, mcpAddress } from "./agents";

describe("agents", () => {
  const k = { id: 1, name: "Desk agent", canChange: true, createdAt: "2026-10-22T07:00:00Z", lastUsedAt: null };
  it("says what a key may do and whether it was used", () => {
    expect(agentWords(k)).toBe("Looks and changes, not used yet");
    expect(agentWords({ ...k, canChange: false, lastUsedAt: new Date().toISOString() })).toMatch(/^Only looks, last used /);
  });
  it("gives the hub's network address, else the panel's own", () => {
    expect(mcpAddress("https://vesper.example.com", "http://192.168.1.21:7900/")).toBe("http://192.168.1.21:7900/mcp");
    expect(mcpAddress("https://vesper.example.com", null)).toBe("https://vesper.example.com/mcp");
    expect(mcpAddress("https://vesper.example.com", undefined)).toBe("https://vesper.example.com/mcp");
  });
  it("writes the lines an agent takes", () => {
    const c = JSON.parse(agentConfig("http://192.168.1.21:7900/mcp", "vsp_x"));
    expect(c.mcpServers.vesper).toEqual({ type: "http", url: "http://192.168.1.21:7900/mcp", headers: { Authorization: "Bearer vsp_x" } });
  });
});
