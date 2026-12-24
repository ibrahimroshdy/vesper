#!/usr/bin/env python3
"""Write THIRD-PARTY-NOTICES.txt: every third-party component that ships in Vesper, with its licence.

    python3 tools/make_notices.py           # rewrite THIRD-PARTY-NOTICES.txt at the repo root
    python3 tools/make_notices.py --check   # exit 1 if the committed file is out of date, or if
                                            # any licence is off the allowlist below

Offline and deterministic: no network, no dates, no machine paths in the output. It reads

  * `cargo metadata --offline --locked` for both musl targets (the hub and the screen binary are
    the same program, built for x86_64 and aarch64): the crates the `vesper` package links,
    normal dependencies only, proc-macro crates left out (they run in the compiler and never
    ship). Each crate's licence and notice files come from its own directory in the local
    cargo registry, so a `cargo build` (or `cargo fetch`) must have run first;
  * rustc's sysroot (`share/doc/rust`) for the standard library and the LLVM runtime libraries;
  * web/package-lock.json and web/node_modules (`npm ci` in web/ first): the panel's
    production dependency closure, plus the build tools whose code or styles end up in its
    bundle;
  * docs-site/node_modules (`npm ci` in docs-site/ first): the packages whose code or styles
    end up in the documentation's pages;
  * the fonts and data in this repo (assets/fonts-src/Inter-OFL.txt, the tz database headers)
    and the bundled SQLite and tz database inside their crates.

Identical texts (the same words, whatever the wrapping) are written once, numbered [T1], [T2]
and so on, and each component names the texts that apply to it.
"""
from __future__ import annotations

import json
import os
import re
import subprocess
import sys
import textwrap

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "THIRD-PARTY-NOTICES.txt")
TARGETS = ["x86_64-unknown-linux-musl", "aarch64-unknown-linux-musl"]

# Licences a shipped component may carry. An expression passes when one side of every OR and
# every part of every AND is here; `X WITH E` needs X here and E in ALLOWED_EXCEPTIONS.
ALLOWED = {
    "MIT",
    "Apache-2.0",
    "ISC",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "Zlib",
    "Unicode-3.0",
    "CDLA-Permissive-2.0",
    "OFL-1.1",
    "0BSD",
    "BSL-1.0",
    "Unlicense",
    "public-domain",
}
ALLOWED_EXCEPTIONS = {"LLVM-exception"}

# Licence and notice files: at a package's top level, and any nested ones (a vendored part).
LICENCE_FILE = re.compile(r"^(third[-_]party[-_])?(licen[cs]e|copying|copyright|notice|unlicense)([._-].*)?$", re.I)
# Nested files that do not ship: libsqlite3-sys builds `sqlite3/` with the `bundled` feature,
# never `sqlcipher/`.
SKIP_NESTED = {("libsqlite3-sys", "sqlcipher")}

# What the documentation ships besides its own pages: Astro's client scripts, Starlight's
# components, Expressive Code's code blocks, Pagefind's search and its default UI. Vite's module
# preload helper and Rolldown's runtime helpers are in the built scripts of both sites.
DOCS_PACKAGES = [
    "astro",
    "@astrojs/starlight",
    "astro-expressive-code",
    "expressive-code",
    "@expressive-code/core",
    "@expressive-code/plugin-frames",
    "@expressive-code/plugin-shiki",
    "@expressive-code/plugin-text-markers",
    "pagefind",
    "@pagefind/default-ui",
    "vite",
    "rolldown",
]
# Built into the panel's bundle but devDependencies: Vite's module preload helper, Rolldown's
# runtime helpers (the CommonJS interop around React), Tailwind's preflight and utilities.
PANEL_BUILD_PACKAGES = ["vite", "rolldown", "tailwindcss"]

RULE = "=" * 100
THIN = "-" * 100


class Fail(Exception):
    pass


# ---- texts -----------------------------------------------------------------------------------


def norm(text: str) -> str:
    lines = [l.rstrip() for l in text.replace("\r\n", "\n").replace("\r", "\n").split("\n")]
    while lines and not lines[0]:
        lines.pop(0)
    while lines and not lines[-1]:
        lines.pop()
    return "\n".join(lines)


# Long passages that many licence files share word for word while differing elsewhere (a
# copyright line, an appendix): each is written once and the file keeps a pointer in its place.
SHARED = [
    (
        "the Apache License 2.0's terms and conditions",
        re.compile(
            r"[^\n]*TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION.*?END OF TERMS AND CONDITIONS[^\n]*",
            re.S,
        ),
    ),
    (
        "the MIT licence's permission notice and disclaimer",
        re.compile(
            r"[^\n]*Permission\s+is\s+hereby\s+granted,\s+free\s+of\s+charge,\s+to\s+any\s+person\s+obtaining"
            r".*?DEALINGS\s+IN\s+THE\s+SOFTWARE\.[^\n]*",
            re.S,
        ),
    ),
]


class Texts:
    """Every distinct text once, numbered in the order first used."""

    def __init__(self) -> None:
        self.by_key: dict[str, int] = {}
        self.texts: list[str] = []
        self.users: list[list[str]] = []

    def ref(self, text: str, user: str) -> str:
        text = norm(text)
        for label, rx in SHARED:
            text = rx.sub(lambda m: f"[{label}: {self.whole(textwrap.dedent(m.group(0)), user)}]", text)
        return self.whole(text, user)

    def whole(self, text: str, user: str) -> str:
        text = norm(text)
        key = " ".join(text.split())
        if key not in self.by_key:
            self.by_key[key] = len(self.texts)
            self.texts.append(text)
            self.users.append([])
        i = self.by_key[key]
        if user not in self.users[i]:
            self.users[i].append(user)
        return f"[T{i + 1}]"


def read(path: str) -> str:
    with open(path, encoding="utf-8", errors="replace") as f:
        return f.read()


def licence_files(directory: str, name: str) -> list[tuple[str, str]]:
    """(relative path, text) for each licence or notice file, top level first, then nested."""
    top, nested = [], []
    for here, dirs, files in os.walk(directory):
        dirs[:] = sorted(d for d in dirs if d not in ("node_modules", ".git"))
        rel = os.path.relpath(here, directory)
        if rel != "." and any(rel.split(os.sep)[0] == s for n, s in SKIP_NESTED if n == name):
            continue
        for f in sorted(files):
            if LICENCE_FILE.match(f) or (rel != "." and rel.split(os.sep)[0] == "licenses"):
                path = f if rel == "." else os.path.join(rel, f).replace(os.sep, "/")
                (top if rel == "." else nested).append((path, read(os.path.join(here, f))))
    return top + nested


# ---- SPDX expressions ------------------------------------------------------------------------


def tokens(expr: str) -> list[str]:
    # The old crates.io form `MIT/Apache-2.0` is an OR.
    return re.findall(r"\(|\)|[^\s()]+", expr.replace("/", " OR "))


def allowed(expr: str) -> bool:
    toks = tokens(expr)
    pos = 0

    def peek() -> str | None:
        return toks[pos] if pos < len(toks) else None

    def take() -> str:
        nonlocal pos
        pos += 1
        return toks[pos - 1]

    def atom() -> bool:
        t = take()
        if t == "(":
            v = any_of()
            if take() != ")":
                raise Fail(f"unbalanced licence expression: {expr}")
            return v
        if peek() == "WITH":
            take()
            return t in ALLOWED and take() in ALLOWED_EXCEPTIONS
        return t in ALLOWED

    def all_of() -> bool:
        v = atom()
        while peek() == "AND":
            take()
            v = atom() and v
        return v

    def any_of() -> bool:
        v = all_of()
        while peek() == "OR":
            take()
            v = all_of() or v
        return v

    ok = any_of()
    if pos != len(toks):
        raise Fail(f"could not read licence expression: {expr}")
    return ok


# ---- Rust ------------------------------------------------------------------------------------


def run(cmd: list[str]) -> str:
    try:
        return subprocess.run(cmd, cwd=ROOT, check=True, capture_output=True, text=True).stdout
    except FileNotFoundError as e:
        raise Fail(f"{cmd[0]} not found") from e
    except subprocess.CalledProcessError as e:
        raise Fail(f"{' '.join(cmd)} failed:\n{e.stderr.strip()}") from e


def shipped_crates(target: str) -> dict[tuple[str, str], dict]:
    meta = json.loads(
        run(["cargo", "metadata", "--format-version", "1", "--offline", "--locked", "--filter-platform", target])
    )
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    root = next(p["id"] for p in meta["packages"] if p["name"] == "vesper" and p["source"] is None)
    seen, stack = set(), [root]
    while stack:
        i = stack.pop()
        if i in seen:
            continue
        seen.add(i)
        for d in nodes[i]["deps"]:
            if not any(k["kind"] is None for k in d["dep_kinds"]):
                continue
            if any("proc-macro" in t["kind"] for t in packages[d["pkg"]]["targets"]):
                continue
            stack.append(d["pkg"])
    return {
        (packages[i]["name"], packages[i]["version"]): packages[i] for i in seen if packages[i]["source"] is not None
    }


def comment_header(path: str) -> str:
    """The first /* ... */ block of a source file, without its comment markers."""
    text = read(path)
    m = re.match(r"\s*/\*(.*?)\*/", text, re.S)
    if not m:
        raise Fail(f"no header comment in {path}")
    return "\n".join(re.sub(r"^\s*\*+ ?", "", l) for l in m.group(1).split("\n"))


def rust_section(texts: Texts, toolchain: dict) -> tuple[list[str], list[tuple[str, str]], list[str]]:
    by_target = {t: shipped_crates(t) for t in TARGETS}
    every = {}
    for t in TARGETS:
        every.update(by_target[t])
    out: list[str] = []
    licences: list[tuple[str, str]] = []
    unsourced: list[str] = []
    for (name, version), p in sorted(every.items()):
        directory = os.path.dirname(p["manifest_path"])
        expr = p["license"] or "UNKNOWN"
        user = f"{name} {version}"
        licences.append((user, expr))
        out.append("")
        out.append(f"{name} {version}")
        out.append(f"  Licence: {expr}")
        if p.get("repository"):
            out.append(f"  Source: {p['repository']}")
        only = [t.split("-")[0] for t in TARGETS if (name, version) not in by_target[t]]
        if only:
            out.append(f"  Not in the {', '.join(only)} build.")
        files = licence_files(directory, name)
        refs = [f"{path} {texts.ref(text, user)}" for path, text in files]
        if name == "qrcodegen" and not files:
            refs.append(f"src/lib.rs, its header {texts.ref(comment_header(os.path.join(directory, 'src/lib.rs')), user)}")
            out.append("  The crate ships no licence file; its MIT notice is the header of src/lib.rs.")
        elif not files:
            authors = ", ".join(re.sub(r"\s*<[^>]*>", "", a) for a in p.get("authors") or []) or "not named"
            mit = toolchain.get("LICENSE-MIT")
            out.append(
                f"  The crate ships no licence file. Its Cargo.toml names {expr} and its author: {authors}."
            )
            if expr == "MIT" and mit:
                refs.append(f"the MIT terms as rustc's LICENSE-MIT states them {texts.ref(mit, user)}")
            else:
                unsourced.append(f"{user}: no licence file in the crate")
        if name == "libsqlite3-sys":
            out.append(f"  Compiles in SQLite {toolchain['sqlite']} (sqlite3/, public domain): see Fonts and data.")
        if name == "chrono-tz":
            out.append(f"  Compiles in the tz database {toolchain['tz']} (tz/, public domain): see Fonts and data.")
        if name == "webpki-roots":
            out.append("  CDLA-Permissive-2.0 asks that the agreement's text travel with the data: it is below.")
        out.append(f"  Texts: {', '.join(refs) if refs else 'none'}")
    return out, licences, unsourced


def rust_toolchain() -> dict:
    sysroot = run(["rustc", "--print", "sysroot"]).strip()
    version = run(["rustc", "--version"]).split()[1]
    docs = os.path.join(sysroot, "share", "doc", "rust")
    found = {"version": version}
    for f in ("COPYRIGHT", "LICENSE-APACHE", "LICENSE-MIT"):
        path = os.path.join(docs, f)
        if os.path.isfile(path):
            found[f] = read(path)
    return found


# ---- JavaScript ------------------------------------------------------------------------------


def licence_of(pkg: dict) -> str:
    lic = pkg.get("license")
    if isinstance(lic, str) and lic.strip():
        return lic.strip()
    if isinstance(lic, dict) and lic.get("type"):
        return lic["type"]
    ids = [l if isinstance(l, str) else l.get("type") for l in pkg.get("licenses") or []]
    ids = [i for i in ids if i]
    if len(ids) == 1:
        return ids[0]
    if ids:
        return "(" + " OR ".join(ids) + ")"
    return "UNKNOWN"


def repo_of(pkg: dict) -> str | None:
    r = pkg.get("repository")
    url = r if isinstance(r, str) else (r or {}).get("url")
    if not url:
        return pkg.get("homepage")
    return re.sub(r"\.git$", "", re.sub(r"^git\+", "", url))


def npm_package(node_modules: str, name: str) -> tuple[dict, str]:
    directory = os.path.join(node_modules, *name.split("/"))
    path = os.path.join(directory, "package.json")
    if not os.path.isfile(path):
        site = os.path.basename(os.path.dirname(node_modules))
        raise Fail(f"{name} is not in {site}/node_modules: run `npm ci` in {site}/ first")
    return json.loads(read(path)), directory


def vite_core_licence(text: str) -> str:
    """Vite's LICENSE.md: its own licence, without the bundled dependencies' (they run in the build)."""
    m = re.search(r"^# Vite core license\s*\n(.*?)^# Licenses of bundled dependencies", text, re.S | re.M)
    if not m:
        raise Fail("vite's LICENSE.md no longer has its 'Vite core license' section")
    return m.group(1)


def npm_entries(texts: Texts, site: str, names: list[str], notes: dict[str, str]) -> tuple[list[str], list[tuple[str, str]], list[str]]:
    node_modules = os.path.join(ROOT, site, "node_modules")
    out, licences, unsourced = [], [], []
    for name in names:
        pkg, directory = npm_package(node_modules, name)
        version, expr = pkg["version"], licence_of(pkg)
        user = f"{name} {version} ({site})"
        licences.append((user, expr))
        out.append("")
        out.append(f"{name} {version}")
        out.append(f"  Licence: {expr}")
        if repo_of(pkg):
            out.append(f"  Source: {repo_of(pkg)}")
        if name in notes:
            out.append(f"  {notes[name]}")
        files = top_licence_files(directory)
        refs = []
        for f, text in files:
            if name == "vite" and f == "LICENSE.md":
                refs.append(f"LICENSE.md, its 'Vite core license' part {texts.ref(vite_core_licence(text), user)}")
            else:
                refs.append(f"{f} {texts.ref(text, user)}")
        if name == "tailwindcss":
            pre = os.path.join(directory, "src", "css", "LICENSE")
            refs.append(f"src/css/LICENSE, for the preflight {texts.ref(read(pre), user)}")
        if not files:
            if name == "@pagefind/default-ui":
                pf, pf_dir = npm_package(node_modules, "pagefind")
                out.append(
                    "  The package ships no licence file. Its package.json names MIT and the same repository as"
                )
                out.append("  the pagefind package, whose licence files follow.")
                for f, text in top_licence_files(pf_dir):
                    refs.append(f"pagefind {pf['version']}'s {f} {texts.ref(text, user)}")
            else:
                out.append("  The package ships no licence file.")
                unsourced.append(f"{user}: no licence file in the package")
        out.append(f"  Texts: {', '.join(refs) if refs else 'none'}")
    return out, licences, unsourced


def top_licence_files(directory: str) -> list[tuple[str, str]]:
    """A package's top-level licence and notice files; a LICENSE directory counts as its files."""
    found = []
    for f in sorted(os.listdir(directory)):
        path = os.path.join(directory, f)
        if not LICENCE_FILE.match(f):
            continue
        if os.path.isfile(path):
            found.append((f, read(path)))
        elif os.path.isdir(path):
            for g in sorted(os.listdir(path)):
                if os.path.isfile(os.path.join(path, g)):
                    found.append((f"{f}/{g}", read(os.path.join(path, g))))
    return found


def panel_packages() -> list[str]:
    lock = json.loads(read(os.path.join(ROOT, "web", "package-lock.json")))
    names = set()
    for key, entry in lock["packages"].items():
        if not key.startswith("node_modules/") or entry.get("dev") or entry.get("devOptional"):
            continue
        names.add(key.rsplit("node_modules/", 1)[1])
    return sorted(names)


def find_package(name: str) -> str | None:
    for site in ("web", "docs-site"):
        d = os.path.join(ROOT, site, "node_modules", name)
        if os.path.isfile(os.path.join(d, "package.json")):
            return d
    return None


# ---- fonts and data --------------------------------------------------------------------------


def first_line_matching(path: str, pattern: str) -> str:
    for line in read(path).split("\n"):
        m = re.search(pattern, line)
        if m:
            return m.group(1)
    raise Fail(f"{pattern!r} not found in {path}")


def data_facts(crates: dict) -> dict:
    sqlite_dir = os.path.join(crates["libsqlite3-sys"], "sqlite3")
    tz_dir = os.path.join(crates["chrono-tz"], "tz")
    return {
        "sqlite": first_line_matching(os.path.join(sqlite_dir, "sqlite3.h"), r'#define SQLITE_VERSION\s+"([^"]+)"'),
        "sqlite_blessing": comment_header(os.path.join(sqlite_dir, "sqlite3.h")).split("****")[0],
        "tz": first_line_matching(os.path.join(tz_dir, "NEWS"), r"^Release (\S+)"),
        "tz_licence": read(os.path.join(tz_dir, "LICENSE")),
        "tz_assets": first_line_matching(
            os.path.join(ROOT, "crates", "vesper-core", "assets", "countries.tsv"), r"^# tz (\S+)"
        ),
    }


def data_section(texts: Texts, facts: dict, inter_version: str) -> tuple[list[str], list[tuple[str, str]], list[str]]:
    out, licences, unsourced = [], [], []
    ofl = read(os.path.join(ROOT, "assets", "fonts-src", "Inter-OFL.txt"))

    out += [
        "",
        f"Inter {inter_version}, by The Inter Project Authors",
        "  Licence: OFL-1.1",
        "  Source: https://github.com/rsms/inter",
        "  Three static weights in the binary (crates/vesper-core/assets/Inter-*.ttf, instanced from the",
        "  variable font by tools/make_fonts.py), and the Latin subset (Inter-latin.woff2) in the panel",
        "  and the documentation. The font's copyright notice and licence are assets/fonts-src/Inter-OFL.txt.",
        f"  Texts: Inter-OFL.txt {texts.ref(ofl, 'Inter')}",
    ]
    licences.append(("Inter", "OFL-1.1"))

    atlas = find_package("world-atlas")
    out += [
        "",
        "Natural Earth, 1:110m land",
        "  Licence: public domain (Natural Earth's own terms)",
        "  The coastlines in the binary (crates/vesper-core/assets/coast.bin), baked by tools/bake_coast.py",
        "  from land-110m.json in the world-atlas npm package.",
    ]
    licences.append(("Natural Earth", "public-domain"))
    if atlas:
        pkg = json.loads(read(os.path.join(atlas, "package.json")))
        files = [f for f in sorted(os.listdir(atlas)) if LICENCE_FILE.match(f)]
        refs = [f"{f} {texts.ref(read(os.path.join(atlas, f)), 'world-atlas')}" for f in files]
        out.append(f"  world-atlas {pkg['version']}: {licence_of(pkg)}. Texts: {', '.join(refs) or 'none'}")
        licences.append((f"world-atlas {pkg['version']}", licence_of(pkg)))
    else:
        out.append(
            "  world-atlas is in no node_modules here, so its version and its licence text are not recorded."
        )
        unsourced.append("world-atlas: not installed, version and licence text not recorded")

    out += [
        "",
        "The tz database (time zones)",
        "  Licence: public domain",
        f"  Release {facts['tz']} is compiled into the binary by chrono-tz; the country and zone tables",
        f"  (crates/vesper-core/assets/countries.tsv, zone-countries.tsv) come from release {facts['tz_assets']},",
        "  by tools/make_countries.py.",
        f"  Texts: tz/LICENSE, as chrono-tz ships it {texts.ref(facts['tz_licence'], 'tz database')}",
    ]
    licences.append(("tz database", "public-domain"))

    assets = os.path.join(ROOT, "crates", "vesper-server", "assets")
    cldr = first_line_matching(os.path.join(assets, "windows-zones.tsv"), r"^# CLDR (\S+)")
    out += [
        "",
        f"Unicode CLDR {cldr}, windowsZones.xml",
        "  Licence: Unicode-3.0",
        "  The Windows time zone names Outlook and Exchange calendar feeds use, each with its IANA zone",
        "  (crates/vesper-server/assets/windows-zones.tsv), baked by tools/make_windows_zones.py.",
        f"  Texts: crates/vesper-server/assets/cldr-LICENSE {texts.ref(read(os.path.join(assets, 'cldr-LICENSE')), 'Unicode CLDR')}",
    ]
    licences.append(("Unicode CLDR", "Unicode-3.0"))

    out += [
        "",
        f"SQLite {facts['sqlite']}",
        "  Licence: public domain",
        "  The hub's database engine, compiled into the binary from the amalgamation libsqlite3-sys bundles.",
        f"  Texts: the notice at the top of sqlite3.h {texts.ref(facts['sqlite_blessing'], 'SQLite')}",
    ]
    licences.append(("SQLite", "public-domain"))
    return out, licences, unsourced


# ---- the file --------------------------------------------------------------------------------


def generate() -> tuple[str, list[tuple[str, str]], list[str]]:
    texts = Texts()
    toolchain = rust_toolchain()

    # Where the bundled data lives: from the crates' own directories.
    meta = json.loads(run(["cargo", "metadata", "--format-version", "1", "--offline", "--locked"]))
    dirs = {p["name"]: os.path.dirname(p["manifest_path"]) for p in meta["packages"] if p["source"]}
    facts = data_facts(dirs)
    toolchain.update(sqlite=facts["sqlite"], tz=facts["tz"])

    rust, rust_lic, unsourced = rust_section(texts, toolchain)

    runtime: list[str] = []
    runtime_lic: list[tuple[str, str]] = []
    std_refs = [f"{f} {texts.ref(toolchain[f], 'Rust')}" for f in ("COPYRIGHT", "LICENSE-APACHE", "LICENSE-MIT") if f in toolchain]
    runtime += [
        "",
        f"The Rust standard library {toolchain['version']}",
        "  Licence: MIT OR Apache-2.0; LLVM's parts: Apache-2.0 WITH LLVM-exception",
        "  std, core and alloc, and the runtime libraries rustc links into a musl binary: compiler-builtins,",
        "  with parts of LLVM's compiler-rt, and LLVM's libunwind. rustc's COPYRIGHT file covers LLVM.",
        f"  Texts: {', '.join(std_refs) if std_refs else 'not found in rustc sysroot (share/doc/rust)'}",
    ]
    runtime_lic.append((f"Rust {toolchain['version']}", "(MIT OR Apache-2.0) AND Apache-2.0 WITH LLVM-exception"))
    if not std_refs:
        unsourced.append("Rust standard library: share/doc/rust not found in the sysroot")
    runtime += [
        "",
        "musl libc",
        "  Licence: MIT",
        "  Statically linked into every musl build of the binary.",
        "  Texts: not included. No copy of musl's COPYRIGHT file was readable where this file was generated.",
    ]
    runtime_lic.append(("musl", "MIT"))
    unsourced.append("musl: COPYRIGHT text not on the generating machine (licence named only)")

    panel_names = panel_packages()
    panel, panel_lic, u = npm_entries(
        texts,
        "web",
        panel_names,
        {"tslib": "A dependency of the @dnd-kit packages."} if "tslib" in panel_names else {},
    )
    unsourced += u
    build, build_lic, u = npm_entries(
        texts,
        "web",
        PANEL_BUILD_PACKAGES,
        {
            "vite": "A devDependency; its module preload helper is in the bundle.",
            "rolldown": "Vite's bundler, a devDependency; its runtime helpers are in the bundle.",
            "tailwindcss": "A devDependency; its preflight (base styles) and utilities are in the panel's CSS.",
        },
    )
    unsourced += u
    docs, docs_lic, u = npm_entries(
        texts,
        "docs-site",
        DOCS_PACKAGES,
        {
            "pagefind": "Writes the search index and its scripts, styles and WebAssembly into /docs/pagefind/.",
            "@pagefind/default-ui": "The search box's interface, a compiled Svelte component (its CSS carries svelte- class names).",
            "vite": "Astro's bundler; its module preload helper is in the documentation's scripts.",
            "rolldown": "Vite's bundler; its runtime helpers are in the documentation's scripts.",
        },
    )
    unsourced += u
    unsourced.append(
        "@pagefind/default-ui: the Svelte runtime compiled into it has no licence text in the package"
    )
    unsourced.append("pagefind: the licences of what its WebAssembly is compiled from are not listed here")

    data, data_lic, u = data_section(texts, facts, inter_font_version())
    unsourced += u

    licences = rust_lic + runtime_lic + panel_lic + build_lic + docs_lic + data_lic

    counts: dict[str, int] = {}
    for _, expr in licences:
        counts[expr] = counts.get(expr, 0) + 1

    o: list[str] = []
    o += [
        "Vesper: third-party notices",
        "",
        "Vesper is Copyright (C) 2026 Ibrahim Roshdy and licensed under the GNU Affero General Public",
        "License, version 3 only (AGPL-3.0-only): see LICENSE and NOTICE. This file names the third-party",
        "software, fonts and data that ship with it, each with its licence and the licence's text.",
        "",
        "It covers every copy of Vesper: the vesper binary (the hub, and the screen binary, which is the",
        "same program) for x86_64 and aarch64 Linux, the panel and the documentation built into it, and",
        "the container image. The hub serves this file at /notices.txt; `vesper notices` prints it.",
        "",
        "Generated by tools/make_notices.py from the local cargo registry, rustc's sysroot, web/node_modules",
        "and docs-site/node_modules. `python3 tools/make_notices.py --check` fails when this file is out of",
        "date or a licence is off its allowlist. Identical texts are written once, in section 6, and each",
        "component names its texts as [T1], [T2] and so on.",
        "",
        "Contents",
        f"  1. Rust crates compiled into the binary ({len(rust_lic)})",
        "  2. The Rust standard library and musl",
        f"  3. The panel: npm packages in its bundle ({len(panel_lic)}), and build tools whose code is in it ({len(build_lic)})",
        f"  4. The documentation: npm packages in its pages ({len(docs_lic)})",
        "  5. Fonts and data",
        f"  6. Licence texts ({len(texts.texts)})",
        "",
        "Licences, by how many components carry each:",
    ]
    for expr, n in sorted(counts.items(), key=lambda kv: (-kv[1], kv[0])):
        o.append(f"  {n:4d}  {expr}")

    def section(title: str) -> None:
        o.extend(["", RULE, title, RULE])

    section(f"1. Rust crates compiled into the binary ({len(rust_lic)})")
    o.append("The crates the vesper package links for x86_64-unknown-linux-musl and aarch64-unknown-linux-musl,")
    o.append("as resolved by Cargo.lock, each shipped as published to crates.io.")
    o += rust
    section("2. The Rust standard library and musl")
    o += runtime[1:]
    section(f"3. The panel ({len(panel_lic)} + {len(build_lic)})")
    o.append("The production dependencies in web/package-lock.json, bundled into the panel's scripts:")
    o += panel
    o.append("")
    o.append(THIN)
    o.append("Build tools whose code or styles are in the panel's bundle:")
    o += build
    section(f"4. The documentation ({len(docs_lic)})")
    o.append("The packages whose code or styles are in the documentation's built pages:")
    o += docs
    section("5. Fonts and data")
    o += data[1:]
    section(f"6. Licence texts ({len(texts.texts)})")
    for i, text in enumerate(texts.texts):
        users = texts.users[i]
        o.append("")
        o.append(THIN)
        named = ", ".join(users[:6]) + (f" and {len(users) - 6} more" if len(users) > 6 else "")
        o.append(f"[T{i + 1}]  for {named}")
        o.append("")
        o.append(text)
    o.append("")
    return "\n".join(o), licences, unsourced


def inter_font_version() -> str:
    """Inter's version from the font itself (its name table, record 5), without fontTools."""
    import struct

    path = os.path.join(ROOT, "crates", "vesper-core", "assets", "Inter-Bold.ttf")
    data = open(path, "rb").read()
    num = struct.unpack(">H", data[4:6])[0]
    for i in range(num):
        tag, _, off, _ = struct.unpack(">4sIII", data[12 + 16 * i : 28 + 16 * i])
        if tag == b"name":
            _, count, strings = struct.unpack(">HHH", data[off : off + 6])
            for j in range(count):
                pid, _, _, nid, length, soff = struct.unpack(">HHHHHH", data[off + 6 + 12 * j : off + 18 + 12 * j])
                if nid == 5 and pid == 3:
                    raw = data[off + strings + soff : off + strings + soff + length].decode("utf-16-be")
                    m = re.match(r"Version (\S+?);", raw)
                    if m:
                        return m.group(1)
    raise Fail(f"no version in {path}")


def main(argv: list[str]) -> int:
    check = "--check" in argv
    try:
        text, licences, unsourced = generate()
    except Fail as e:
        print(f"make_notices: {e}", file=sys.stderr)
        return 2
    bad = [(who, expr) for who, expr in licences if not allowed(expr)]
    for who, expr in bad:
        print(f"make_notices: {who}: {expr} is not on the allowlist", file=sys.stderr)
    counts: dict[str, int] = {}
    for _, expr in licences:
        counts[expr] = counts.get(expr, 0) + 1
    if check:
        try:
            committed = read(OUT)
        except FileNotFoundError:
            committed = None
        if committed != text:
            print(
                "make_notices: THIRD-PARTY-NOTICES.txt is out of date: run python3 tools/make_notices.py",
                file=sys.stderr,
            )
            if committed is not None:
                old, new = committed.split("\n"), text.split("\n")
                for n, (a, b) in enumerate(zip(old + [""] * len(new), new + [""] * len(old))):
                    if a != b:
                        print(f"  first difference at line {n + 1}:\n  - {a}\n  + {b}", file=sys.stderr)
                        break
            return 1
        if bad:
            return 1
        print(f"make_notices: THIRD-PARTY-NOTICES.txt is current ({len(licences)} components, all allowed)")
        return 0
    with open(OUT, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)
    print(f"make_notices: wrote THIRD-PARTY-NOTICES.txt, {len(text.encode()) // 1024} KiB, {len(licences)} components")
    for expr, n in sorted(counts.items(), key=lambda kv: (-kv[1], kv[0])):
        print(f"  {n:4d}  {expr}")
    if unsourced:
        print("not sourced:")
        for u in unsourced:
            print(f"  {u}")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
