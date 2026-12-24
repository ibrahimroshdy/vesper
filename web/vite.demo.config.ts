/**
 * The documentation's demo: the panel with a hub inside the page (`src/demo/`), built to
 * `dist-demo/` and put at `demo/` in the published documentation (`tools/demo.sh`). Never part of a
 * hub.
 */
import { copyFileSync, cpSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import react from "@vitejs/plugin-react";
import { defineConfig, type Plugin } from "vite";

const here = (p: string) => fileURLToPath(new URL(p, import.meta.url));
const docs = (process.env.VESPER_DOCS_BASE ?? "/vesper").replace(/\/+$/, "");
const site = process.env.VESPER_DOCS_SITE ?? "";
const base = `${docs}/demo/`;
const out = here("./dist-demo");

const TITLE = "Vesper live demo: a self-hosted dashboard for any screen";
const WORDS = "Try Vesper in your browser: change the pages, colours and widgets of a self-hosted screen dashboard and watch the screen follow. Example data, nothing to install.";

/** The panel's pages a visitor can reload: a static site needs a file for each. */
const PAGES = ["now", "homelab", "world", "sky", "weather", "markets", "money", "ahead"];
const ROUTES = [
  "login",
  "messages",
  "templates",
  "history",
  "settings",
  "screens",
  "layouts",
  ...["living-room", "kitchen"].flatMap((s) => [`screens/${s}`, `screens/${s}/mirror`, `layouts/${s}`, ...PAGES.map((p) => `layouts/${s}/pages/${p}`)]),
  "layouts/living-room/pages/custom-1",
];

function demo(): Plugin {
  return {
    name: "vesper-demo",
    enforce: "pre",
    resolveId(id, from) {
      if (id === "./hub-fetch" && from?.endsWith("/src/api/index.ts")) return here("./src/demo/hub-fetch.ts");
    },
    // The example hub reads the repository's files; in a page they are part of the script.
    transform(code, id) {
      if (!id.includes("/src/mock/") || !code.includes("readFileSync")) return;
      const inlined = code
        .replace(/readFileSync\(\s*new URL\("([^"]+)", import\.meta\.url\),\s*"utf8",?\s*\)/g, (_, p: string) =>
          JSON.stringify(readFileSync(resolve(dirname(id), p), "utf8")),
        )
        .replace(/^import \{ readFileSync \} from "node:fs";$/m, "");
      if (inlined.includes("readFileSync(")) throw new Error(`${id} reads a file the demo cannot`);
      return { code: inlined, map: null };
    },
    transformIndexHtml: {
      order: "pre",
      handler: (html) =>
        html
          .replace("/src/main.tsx", "/src/demo/main.tsx")
          .replace("<title>Vesper</title>", `<title>${TITLE}</title>`)
          .replace(/<meta name="description" content="[^"]*" \/>/, `<meta name="description" content="${WORDS}" />${site ? `\n    <link rel="canonical" href="${site}${base}" />` : ""}`)
          .replace(/\s*<link rel="manifest"[^>]*>/, "")
          .replace(/href="\/(icon\.svg|apple-touch-icon\.png)"/g, `href="${base}$1"`),
    },
    closeBundle() {
      for (const r of ROUTES) {
        mkdirSync(join(out, r), { recursive: true });
        copyFileSync(join(out, "index.html"), join(out, r, "index.html"));
      }
      const text = (f: string) => readFileSync(here(`../${f}`), "utf8");
      writeFileSync(join(out, "licence.txt"), text("LICENSE"));
      writeFileSync(join(out, "notices.txt"), `${text("NOTICE")}\n${text("THIRD-PARTY-NOTICES.txt")}`);
      for (const f of ["icon.svg", "apple-touch-icon.png"]) cpSync(here(`./public/${f}`), join(out, f));
    },
  };
}

export default defineConfig({
  base,
  publicDir: false,
  plugins: [demo(), react()],
  define: {
    "import.meta.env.VITE_DEMO": JSON.stringify("1"),
    "import.meta.env.VITE_DOCS": JSON.stringify(docs),
    "import.meta.env.VITE_PANEL_ORIGIN": JSON.stringify("https://vesper.example.com"),
    "import.meta.env.VITE_APP_VERSION": JSON.stringify(process.env.APP_VERSION ?? ""),
  },
  build: { target: "es2022", sourcemap: false, outDir: "dist-demo", emptyOutDir: true },
});
