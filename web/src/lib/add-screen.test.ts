import { describe, expect, it } from "vitest";
import { addScreen } from "./add-screen";

const origin = "https://vesper.example.com";

describe("Add a screen", () => {
  it("gives the install command and the browser screen's whole link when the hub knows its screen address", () => {
    expect(addScreen(origin, "http://192.168.1.20:7900")).toEqual({
      kind: "ready",
      install: "curl -fsSL http://192.168.1.20:7900/install | sudo sh",
      display: "http://192.168.1.20:7900/display",
    });
  });

  it("says how to set the screen address instead of a command that cannot work", () => {
    const a = addScreen(origin, null);
    expect(a.kind).toBe("no-address");
    // A browser screen needs no screen address: it talks to the hub it was opened from.
    expect(a.display).toBe("https://vesper.example.com/display");
    expect("install" in a).toBe(false);
  });

  it("a hub that was told nothing: the panel's own address, when a screen can reach it", () => {
    expect(addScreen("http://192.168.1.10:7900", null)).toEqual({
      kind: "ready",
      install: "curl -fsSL http://192.168.1.10:7900/install | sudo sh",
      display: "http://192.168.1.10:7900/display",
    });
    for (const own of ["http://localhost:7900", "http://127.0.0.1:7900", "http://[::1]:7900"])
      expect(addScreen(own, null).kind, own).toBe("no-address");
  });

  it("an older hub that does not say: the command, as before", () => {
    expect(addScreen(origin, undefined)).toEqual({
      kind: "ready",
      install: "curl -fsSL https://vesper.example.com/install | sudo sh",
      display: "https://vesper.example.com/display",
    });
  });

  it("drops a trailing slash", () => {
    expect(addScreen("https://vesper.example.com/", "http://10.0.0.2:30790/").display).toBe("http://10.0.0.2:30790/display");
  });
});
