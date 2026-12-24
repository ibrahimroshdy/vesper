/**
 * Vesper panel service worker: installability and the app shell, nothing else.
 *
 * The shell (HTML, JS, CSS, font, icons) is cached so the panel opens at once from the home
 * screen. /api is NEVER cached: not the data, not the mirror frames, not the previews. An
 * offline open shows the shell and says the hub cannot be reached, never an old picture
 * passed off as what a screen shows now.
 *
 * A new worker waits until the owner says Reload (src/lib/sw.ts, the update prompt).
 */
/* The build writes its own mark here (src/lib/sw-build.ts): another build is another worker, which
 * is how an open panel learns of it, with a cache of its own. */
const VERSION = "vesper-panel-@@BUILD@@";
/** The hub's own pages beside the panel: the docs, the browser screen's page, the browser mirror
 * and its frames, the screen installer and binaries, the metrics, the licence and the notices.
 * Never answered here, never put in the shell's place. */
const NOT_THE_PANEL = [
  "/docs",
  "/display",
  "/mirror",
  "/frame.png",
  "/install",
  "/kiosk",
  "/mcp",
  "/metrics",
  "/favicon.svg",
  "/licence.txt",
  "/notices.txt",
];
const SHELL = ["/", "/manifest.webmanifest", "/icon.svg", "/icon-192.png", "/icon-512.png"];

self.addEventListener("install", (event) => {
  event.waitUntil(caches.open(VERSION).then((cache) => cache.addAll(SHELL)));
});

self.addEventListener("message", (event) => {
  if (event.data && event.data.type === "SKIP_WAITING") void self.skipWaiting();
});

self.addEventListener("activate", (event) => {
  event.waitUntil(
    caches
      .keys()
      .then((keys) => Promise.all(keys.filter((k) => k !== VERSION).map((k) => caches.delete(k))))
      .then(() => self.clients.claim()),
  );
});

self.addEventListener("fetch", (event) => {
  const url = new URL(event.request.url);
  if (event.request.method !== "GET") return;
  if (url.origin !== self.location.origin) return;
  if (url.pathname.startsWith("/api")) return; // always live, never cached
  if (NOT_THE_PANEL.some((p) => url.pathname === p || url.pathname.startsWith(`${p}/`))) return;

  // Navigations: network first (a fresh build wins), the cached shell offline.
  if (event.request.mode === "navigate") {
    event.respondWith(
      fetch(event.request)
        .then((res) => {
          const copy = res.clone();
          caches.open(VERSION).then((c) => c.put("/", copy)).catch(() => {});
          return res;
        })
        .catch(() => caches.match("/")),
    );
    return;
  }

  // Hashed static files: cache first (immutable by name).
  event.respondWith(
    caches.match(event.request).then(
      (hit) =>
        hit ??
        fetch(event.request).then((res) => {
          if (res.ok) {
            const copy = res.clone();
            caches.open(VERSION).then((c) => c.put(event.request, copy)).catch(() => {});
          }
          return res;
        }),
    ),
  );
});
