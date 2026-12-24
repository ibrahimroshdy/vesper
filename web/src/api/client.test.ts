import { describe, expect, it, vi } from "vitest";
import { defaultLayout } from "../mock/seed";
import { createClient, HubError } from "./client";

interface Seen {
  method: string;
  url: string;
  headers: Record<string, string>;
  body: string | null;
}

function recorder(answer: (s: Seen) => Response = () => new Response(null, { status: 204 })) {
  const seen: Seen[] = [];
  const fetchImpl = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
    const headers: Record<string, string> = {};
    new Headers(init?.headers).forEach((v, k) => {
      headers[k] = v;
    });
    const s: Seen = {
      method: init?.method ?? "GET",
      url: String(input),
      headers,
      body: (init?.body as string | undefined) ?? null,
    };
    seen.push(s);
    return answer(s);
  });
  return { seen, fetchImpl: fetchImpl as unknown as typeof fetch };
}

const json = (status: number, body: unknown) =>
  new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json" },
  });

describe("the hub client speaks the contract", () => {
  it("signs in with the password and sends the cookie", async () => {
    const r = recorder();
    await createClient(r.fetchImpl).login("pw");
    expect(r.seen[0]).toMatchObject({
      method: "POST",
      url: "/api/v1/auth/login",
      body: JSON.stringify({ password: "pw" }),
    });
    expect(r.seen[0]!.headers["content-type"]).toBe("application/json");
    expect(r.fetchImpl).toHaveBeenCalledWith(
      "/api/v1/auth/login",
      expect.objectContaining({ credentials: "same-origin" }),
    );
  });

  it("lists screens with only the query it was given", async () => {
    const r = recorder(() => json(200, { items: [], total: 0, pending: [] }));
    const c = createClient(r.fetchImpl);
    await c.screens({});
    await c.screens({ q: "kitchen screen", status: "online", page: 2 });
    expect(r.seen.map((s) => s.url)).toEqual([
      "/api/v1/screens",
      "/api/v1/screens?q=kitchen+screen&status=online&page=2",
    ]);
  });

  it("escapes slugs in paths", async () => {
    const r = recorder(() => json(200, {}));
    await createClient(r.fetchImpl).screen("mum's screen");
    expect(r.seen[0]!.url).toBe("/api/v1/screens/mum's%20screen");
  });

  it("puts a layout with its base rev", async () => {
    const r = recorder(() => json(200, { rev: 3, versionId: 9, appliedTo: 2 }));
    const layout = defaultLayout();
    const ans = await createClient(r.fetchImpl).saveLayout("living-room", { layout, baseRev: 2 });
    expect(ans).toEqual({ rev: 3, versionId: 9, appliedTo: 2 });
    expect(r.seen[0]).toMatchObject({ method: "PUT", url: "/api/v1/layouts/living-room" });
    expect(JSON.parse(r.seen[0]!.body!)).toEqual({ layout, baseRev: 2 });
  });

  it("turns 409 and 422 into errors that keep the key", async () => {
    const r = recorder((s) =>
      s.url.endsWith("/a")
        ? json(409, { error: "Someone changed this layout first" })
        : json(422, { error: "Dwell is 8 to 60 seconds", key: "rotation[3].dwell" }),
    );
    const c = createClient(r.fetchImpl);
    const stale = await c.saveLayout("a", { layout: defaultLayout(), baseRev: 1 }).catch((e) => e);
    expect(stale).toBeInstanceOf(HubError);
    expect(stale).toMatchObject({ status: 409, message: "Someone changed this layout first" });
    const bad = await c.saveLayout("b", { layout: defaultLayout(), baseRev: 1 }).catch((e) => e);
    expect(bad).toMatchObject({ status: 422, key: "rotation[3].dwell" });
  });

  it("tells the app a 401 happened, except while signing in", async () => {
    const r = recorder(() => json(401, { error: "Sign in first" }));
    const onSignedOut = vi.fn();
    const c = createClient(r.fetchImpl, { onSignedOut });
    await c.screens({}).catch(() => undefined);
    expect(onSignedOut).toHaveBeenCalledTimes(1);
    await c.login("wrong").catch(() => undefined);
    expect(onSignedOut).toHaveBeenCalledTimes(1);
  });

  it("the hub's words start like a sentence, and a name or a key in front stays as it is", async () => {
    const said = async (error: string) => {
      const r = recorder(() => json(422, { error }));
      return ((await createClient(r.fetchImpl).catalog().catch((x) => x)) as HubError).message;
    };
    expect(await said("place search is not answering")).toBe("Place search is not answering");
    expect(await said("the screen's font cannot draw X")).toBe("The screen's font cannot draw X");
    expect(await said("caldav.example.com did not answer")).toBe("caldav.example.com did not answer");
    expect(await said("iCloud refused that")).toBe("iCloud refused that");
    expect(await said("layouts[0]: no such widget")).toBe("layouts[0]: no such widget");
  });

  it("an error with no JSON body still says something plain", async () => {
    const r = recorder(() => new Response("upstream", { status: 502 }));
    const e = await createClient(r.fetchImpl)
      .catalog()
      .catch((x) => x);
    expect(e).toMatchObject({ status: 502, message: "The hub answered 502" });
  });

  it("posts a draft for its preview and returns the picture", async () => {
    const r = recorder(
      () => new Response(new Uint8Array([1, 2, 3]), { headers: { "content-type": "image/png" } }),
    );
    const blob = await createClient(r.fetchImpl).preview("living-room", defaultLayout(), {
      page: "markets",
    });
    expect(blob.size).toBe(3);
    expect(r.seen[0]).toMatchObject({
      method: "POST",
      url: "/api/v1/layouts/living-room/preview.png?page=markets",
    });
  });

  it("the screen side carries its key as a bearer token", async () => {
    const r = recorder((s) =>
      s.url.endsWith("/enrol") ? json(200, { code: "KQ7DXM" }) : json(403, { state: "pending", code: "KQ7DXM" }),
    );
    const c = createClient(r.fetchImpl);
    const body = {
      key: "k",
      version: "browser",
      profile: { width: 1280, height: 800, depth: "rgb" as const, refreshSecs: 1, animated: false },
    };
    expect(await c.enrol("k", body)).toEqual({ code: "KQ7DXM" });
    expect(await c.screenState("k")).toEqual({ kind: "pending", code: "KQ7DXM" });
    expect(r.seen.every((s) => s.headers.authorization === "Bearer k")).toBe(true);
  });

  it("a frame asks with its last ETag and understands 304", async () => {
    const r = recorder((s) =>
      s.headers["if-none-match"] === '"a"'
        ? new Response(null, { status: 304 })
        : new Response(new Uint8Array([9]), { headers: { etag: '"a"' } }),
    );
    const c = createClient(r.fetchImpl);
    const first = await c.frame("k", null);
    expect(first).toMatchObject({ changed: true, etag: '"a"' });
    const second = await c.frame("k", '"a"');
    expect(second).toEqual({ changed: false });
  });

  it("a forgotten screen key reads as forgotten", async () => {
    const r = recorder(() => json(401, { error: "Unknown screen" }));
    const onSignedOut = vi.fn();
    expect(await createClient(r.fetchImpl, { onSignedOut }).screenState("k")).toEqual({
      kind: "forgotten",
    });
    expect(onSignedOut).not.toHaveBeenCalled();
  });
});

describe("v2 calls (plan C6)", () => {
  it("search sends the words and the group as query parameters", async () => {
    const r = recorder(() => json(200, []));
    const c = createClient(r.fetchImpl);
    await c.searchPlace("Lon");
    await c.searchSymbol("gold", "metals");
    await c.searchSymbol("");
    await c.widgets();
    expect(r.seen.map((s) => s.url)).toEqual([
      "/api/v1/search/place?q=Lon",
      "/api/v1/search/symbol?q=gold&group=metals",
      "/api/v1/search/symbol",
      "/api/v1/widgets",
    ]);
  });

  it("a preview against `before` posts the draft and reads X-Vesper-Changed", async () => {
    const r = recorder(
      () =>
        new Response("png", {
          status: 200,
          headers: { "content-type": "image/png", "X-Vesper-Changed": "672,88,588,440;20,540,1240,184" },
        }),
    );
    const out = await createClient(r.fetchImpl).previewChanged("living-room", defaultLayout(), { page: "weather", before: 4 });
    expect(r.seen[0]).toMatchObject({ method: "POST", url: "/api/v1/layouts/living-room/preview.png?page=weather&before=4" });
    expect(JSON.parse(r.seen[0]!.body!)).toEqual(defaultLayout());
    expect(out.changed).toEqual([
      { x: 672, y: 88, w: 588, h: 440 },
      { x: 20, y: 540, w: 1240, h: 184 },
    ]);
  });

  it("no header is nothing changed", async () => {
    const r = recorder(() => new Response("png", { status: 200 }));
    const out = await createClient(r.fetchImpl).previewChanged("x", defaultLayout(), { before: 1 });
    expect(out.changed).toEqual([]);
  });

  it("a version's changes and its picture of one page", async () => {
    const r = recorder(() => json(200, { rects: [] }));
    const c = createClient(r.fetchImpl);
    await c.versionChanged(7, "weather");
    await c.versionChanged(7);
    await c.versionPreview(7, { page: "sky" }).catch(() => null);
    expect(r.seen.map((s) => s.url)).toEqual([
      "/api/v1/versions/7/changed?page=weather",
      "/api/v1/versions/7/changed",
      "/api/v1/versions/7/preview.png?page=sky",
    ]);
  });
});

describe("the hub's health", () => {
  it("reads the version without asking for a session", async () => {
    const out = vi.fn();
    const r = recorder(() => json(200, { ok: true, version: "v0.1.26", sha: "abc1234" }));
    const h = await createClient(r.fetchImpl, { onSignedOut: out }).health();
    expect(r.seen[0]).toMatchObject({ method: "GET", url: "/api/v1/health" });
    expect(h.version).toBe("v0.1.26");
    expect(out).not.toHaveBeenCalled();
  });
});
