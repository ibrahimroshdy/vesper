import { readFileSync, writeFileSync } from "node:fs";
import react from "@vitejs/plugin-react";
import { defineConfig, type Plugin, type ViteDevServer } from "vite";
import { stampWorker } from "./src/lib/sw-build";

/** The browser screen's page: the hub's own files (crates/vesper-server/src/display_page), not the panel. */
const DISPLAY_PAGE: Record<string, { file: URL; type: string }> = {
  "/display": { file: new URL("../crates/vesper-server/src/display_page/index.html", import.meta.url), type: "text/html; charset=utf-8" },
  "/display/display.js": { file: new URL("../crates/vesper-server/src/display_page/display.js", import.meta.url), type: "text/javascript; charset=utf-8" },
  "/display/manifest.webmanifest": {
    file: new URL("../crates/vesper-server/src/display_page/manifest.webmanifest", import.meta.url),
    type: "application/manifest+json",
  },
  "/display/keep-awake.mp4": { file: new URL("../crates/vesper-server/src/display_page/keep-awake.mp4", import.meta.url), type: "video/mp4" },
  "/display/keep-awake.webm": { file: new URL("../crates/vesper-server/src/display_page/keep-awake.webm", import.meta.url), type: "video/webm" },
  "/display/icon-192.png": { file: new URL("../assets/brand/icon-192.png", import.meta.url), type: "image/png" },
};

/** The licence and the notices, as the hub serves them (crates/vesper/src/notices.rs). */
const NOTICES: Record<string, URL[]> = {
  "/licence.txt": [new URL("../LICENSE", import.meta.url)],
  "/notices.txt": [new URL("../NOTICE", import.meta.url), new URL("../THIRD-PARTY-NOTICES.txt", import.meta.url)],
};

/**
 * `VITE_MOCK=1`: the dev server answers /api from the in-memory mock hub (src/mock/hub.ts),
 * loaded through Vite's own module graph so it is the same TypeScript the tests run, and
 * /display with the hub's own screen page, as the hub serves it (its version the mock's), and
 * /licence.txt and /notices.txt from the repository's files. Without it, /api, /display and the
 * two text files go to a hub on :7900.
 */
function mockHub(): Plugin {
  return {
    name: "vesper-mock-hub",
    configureServer(server: ViteDevServer) {
      let hub: { handle: (r: unknown) => { status: number; headers: Record<string, string>; body: string | null } } | null =
        null;
      server.middlewares.use((req, res, next) => {
        const files = NOTICES[(req.url ?? "").split("?")[0]!];
        if (!files) return next();
        res.setHeader("content-type", "text/plain; charset=utf-8");
        res.end(files.map((f) => readFileSync(f, "utf8")).join("\n"));
      });
      server.middlewares.use((req, res, next) => {
        const path = (req.url ?? "").split("?")[0]!;
        const page = DISPLAY_PAGE[path === "/display/" ? "/display" : path];
        if (!page) return next();
        const bytes = readFileSync(page.file);
        res.setHeader("content-type", page.type);
        res.setHeader("cache-control", "no-cache");
        res.end(path.startsWith("/display/") && path !== "/display/" ? bytes : bytes.toString("utf8").replace("@@VERSION@@", "v0.0.0"));
      });
      server.middlewares.use(async (req, res, next) => {
        if (!req.url?.startsWith("/api/")) return next();
        // A request the browser gave up on (a mirror frame on a page that left) must not
        // take the dev server down with it.
        try {
        if (!hub) {
          const mod = await server.ssrLoadModule("/src/mock/hub.ts");
          hub = mod.createHub({ seed: process.env.VITE_MOCK_SEED ?? "demo" });
        }
        const chunks: Buffer[] = [];
        for await (const c of req) chunks.push(c as Buffer);
        const headers: Record<string, string> = {};
        for (const [k, v] of Object.entries(req.headers)) if (typeof v === "string") headers[k] = v;
        const out = hub!.handle({
          method: req.method ?? "GET",
          url: req.url,
          headers,
          body: Buffer.concat(chunks).toString("utf8"),
          ip: req.socket.remoteAddress ?? "local",
        });
        res.statusCode = out.status;
        for (const [k, v] of Object.entries(out.headers)) res.setHeader(k, v);
        res.end(out.body ?? undefined);
        } catch (e) {
          if (!res.headersSent && !res.writableEnded) {
            res.statusCode = 500;
            res.end(JSON.stringify({ error: `The mock hub failed: ${(e as Error).message}` }));
          }
        }
      });
    },
  };
}

/** The built service worker names the build it belongs to, so a tab left open learns of a new one. */
function workerBuild(): Plugin {
  return {
    name: "vesper-worker-build",
    apply: "build",
    writeBundle(out, bundle) {
      const file = `${out.dir}/sw.js`;
      writeFileSync(file, stampWorker(readFileSync(file, "utf8"), Object.keys(bundle)));
    },
  };
}

const mock = process.env.VITE_MOCK === "1";

export default defineConfig({
  plugins: [react(), workerBuild(), ...(mock ? [mockHub()] : [])],
  server: {
    port: Number(process.env.PORT ?? 5173),
    strictPort: true,
    proxy: mock
      ? undefined
      : {
          "/api": "http://localhost:7900",
          "/display": "http://localhost:7900",
          "/licence.txt": "http://localhost:7900",
          "/notices.txt": "http://localhost:7900",
        },
  },
  build: { target: "es2022", sourcemap: false },
});
