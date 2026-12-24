/**
 * The shell: the screen's two black bars become the panel's top bar and dock (spec, "The
 * panel's design"; after TREK's MobileShell).
 *
 * Phone (below 768 px, or a phone on its side): a black top bar floats 12 px under the safe
 * area (back on sub-pages, the title, one actions slot; its height is measured, not assumed),
 * and a black dock floats 12 px above the home indicator with four tabs. Between them <main>
 * is the only scroller, padded clear of both. The tab you are on is a yellow block; tapping
 * it again scrolls to the top.
 *
 * Tablet and desktop: a black sidebar, 240 px with the screens listed live under Screens, folding to an
 * 88 px rail of glyphs over their names (the browser mockups), and a black top bar
 * across the content. Content is centred at 80 rem.
 */
import { Suspense, useEffect, useLayoutEffect, useRef } from "react";
import { Link, NavLink, Outlet, useLocation, useNavigate } from "react-router-dom";
import { useScreens } from "../api";
import { NAV, pageMeta, tabFor } from "../lib/nav";
import { cn } from "../lib/utils";
import { Mark } from "./brand";
import { ChevronLeft, NavGlyph, Rail } from "./icons";
import { PageBoundary } from "./page-boundary";
import { ShellBarProvider, useBarSlot, useBarTitle } from "./shell-bar";
import { IconButton } from "./ui/button";
import { ListSkeleton } from "./ui/skeleton";
import { HubVersion } from "./hub-version";
import { UpdatePrompt } from "./update-prompt";
import { useSidebarFold } from "../lib/sidebar";

function scrollToTop() {
  document.getElementById("scroll-root")?.scrollTo({ top: 0, behavior: "smooth" });
}

function TopBar() {
  const { pathname } = useLocation();
  const meta = pageMeta(pathname);
  const own = useBarTitle();
  const setSlot = useBarSlot();
  const bar = useBarHeight();
  return (
    <header
      data-shell-bar=""
      className="v-bar z-nav max-md:fixed max-md:inset-x-4 max-md:top-[calc(var(--m-safe-top)+12px)] md:shrink-0"
    >
      <div
        ref={bar}
        className="flex min-h-[56px] items-center gap-2 bg-black py-1.5 pl-1.5 pr-1.5 text-white md:min-h-[64px] md:pl-6 md:pr-4"
      >
        {meta.back ? (
          <Link
            to={meta.back}
            viewTransition
            aria-label="Back"
            className="press flex h-11 w-11 shrink-0 items-center justify-center text-white hover:bg-white/10 md:hidden"
          >
            <ChevronLeft />
          </Link>
        ) : (
          <span className="flex h-11 w-11 shrink-0 items-center justify-center text-accent md:hidden">
            <Mark size={26} />
          </span>
        )}
        {meta.back && (
          <Link
            to={meta.back}
            viewTransition
            aria-label="Back"
            className="press hidden h-11 w-11 shrink-0 items-center justify-center text-white hover:bg-white/10 md:-ml-3 md:flex"
          >
            <ChevronLeft />
          </Link>
        )}
        <h1 className="min-w-0 flex-1 text-title font-bold">{own ?? meta.title}</h1>
        <div ref={setSlot} className="flex shrink-0 items-center gap-1 empty:hidden" />
      </div>
    </header>
  );
}

/** The bar grows when a long title wraps, so the room the page leaves for it is measured. */
function useBarHeight() {
  const ref = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el || typeof ResizeObserver === "undefined") return;
    const root = document.documentElement;
    const set = () => {
      const h = Math.round(el.getBoundingClientRect().height);
      if (h > 0 && window.innerWidth < 768) root.style.setProperty("--m-header-h", `${h}px`);
      else root.style.removeProperty("--m-header-h");
    };
    set();
    const ro = new ResizeObserver(set);
    ro.observe(el);
    return () => {
      ro.disconnect();
      root.style.removeProperty("--m-header-h");
    };
  }, []);
  return ref;
}

/**
 * The phone's dock. A tab navigates on the touch itself, not on the click iOS may or may not
 * synthesise (WebKit drops a click when the DOM changed after touchstart).
 */
function Dock() {
  const { pathname, search } = useLocation();
  const navigate = useNavigate();
  const here = `${pathname}${search}`;
  const lit = tabFor(pathname);
  const touchAt = useRef<{ x: number; y: number } | null>(null);
  return (
    <nav
      aria-label="Main"
      className="v-dock fixed inset-x-4 bottom-[calc(env(safe-area-inset-bottom)+12px)] z-nav flex h-[var(--dock-h)] items-stretch gap-1 bg-black p-1.5 md:hidden"
      style={{ touchAction: "manipulation" }}
    >
      {NAV.map((t) => {
        const on = lit === t.to;
        return (
          <NavLink
            key={t.to}
            to={t.to}
            viewTransition
            aria-current={on ? "page" : undefined}
            onTouchStart={(e) => {
              const p = e.touches[0];
              touchAt.current = p ? { x: p.clientX, y: p.clientY } : null;
            }}
            onTouchEnd={(e) => {
              const from = touchAt.current;
              touchAt.current = null;
              const p = e.changedTouches[0];
              if (!from || !p || Math.hypot(p.clientX - from.x, p.clientY - from.y) > 12 || !e.cancelable) return;
              e.preventDefault();
              if (here !== t.to) navigate(t.to, { viewTransition: true });
              else scrollToTop();
            }}
            onClick={(e) => {
              if (here === t.to) {
                e.preventDefault();
                scrollToTop();
              }
            }}
            className={cn(
              "press flex min-w-0 flex-1 flex-col items-center justify-center gap-0.5 text-label",
              on ? "bg-yellow text-ink" : "text-white",
            )}
          >
            <NavGlyph to={t.to} className="h-5 w-5" />
            <span className="whitespace-nowrap">{t.label}</span>
          </NavLink>
        );
      })}
    </nav>
  );
}

function Sidebar() {
  const { rail, toggle } = useSidebarFold();
  const { pathname } = useLocation();
  const lit = tabFor(pathname);
  const label = rail ? "Open the sidebar" : "Fold the sidebar";
  return (
    <aside className="hidden w-60 shrink-0 flex-col overflow-y-auto bg-black text-white md:flex rail:w-[88px]">
      <div className="flex min-h-[64px] items-center gap-2 pl-4 pr-2 rail:flex-col rail:justify-center rail:gap-1 rail:px-0 rail:py-2">
        <Link to="/screens" viewTransition aria-label="Vesper, Screens" className="flex min-w-0 flex-1 items-center gap-2 text-accent rail:flex-none">
          <Mark size={28} />
          <span className="text-title font-black tracking-wide text-white rail:hidden">VESPER</span>
        </Link>
        <IconButton label={label} onBar onClick={toggle}>
          <Rail />
        </IconButton>
      </div>
      <nav aria-label="Main" className="mt-2 grid gap-1 px-2">
        {NAV.map((t) => {
          const on = lit === t.to;
          return (
            <div key={t.to} className="grid gap-1">
              <NavLink
                to={t.to}
                viewTransition
                aria-current={on ? "page" : undefined}
                className={cn(
                  "press flex min-h-[44px] items-center gap-3 px-3 text-body font-bold rail:min-h-[64px] rail:flex-col rail:justify-center rail:gap-1 rail:px-0 rail:text-label",
                  on ? "bg-yellow text-ink" : "text-white hover:bg-white/10",
                )}
              >
                <NavGlyph to={t.to} className="h-5 w-5 shrink-0" />
                <span>{t.label}</span>
              </NavLink>
              {t.to === "/screens" && <SidebarScreens />}
            </div>
          );
        })}
      </nav>
      <HubVersion onBar className="mt-auto px-4 pb-4 pt-6 rail:px-0 rail:text-center" />
    </aside>
  );
}

/** The screens, live, under Screens in the open sidebar (spec B2b): a status square and the name. */
function SidebarScreens() {
  const screens = useScreens({});
  const { pathname } = useLocation();
  const items = screens.data?.items ?? [];
  if (items.length === 0) return null;
  return (
    <ul aria-label="Your screens" className="grid gap-px pb-1 pl-8 rail:hidden">
      {items.map((w) => {
        const here = pathname === `/screens/${w.slug}`;
        return (
          <li key={w.slug}>
            <Link
              to={`/screens/${encodeURIComponent(w.slug)}`}
              viewTransition
              aria-current={here ? "page" : undefined}
              className={cn("press flex min-h-[36px] items-center gap-2 px-2 text-small font-bold", here ? "bg-white/15 text-white" : "text-white hover:bg-white/10")}
            >
              <span aria-hidden className={cn("h-2 w-2 shrink-0", w.online ? "bg-green" : "bg-mute")} />
              <span className="min-w-0">{w.name}</span>
              <span className="sr-only">{w.online ? ", online" : ", offline"}</span>
            </Link>
          </li>
        );
      })}
    </ul>
  );
}

export function Shell() {
  const { pathname } = useLocation();
  // A new page starts at its top.
  useEffect(() => {
    document.getElementById("scroll-root")?.scrollTo({ top: 0 });
  }, [pathname]);
  return (
    <ShellBarProvider>
      <div className="flex h-[100dvh] flex-col overflow-hidden md:flex-row">
        <Sidebar />
        <div className="flex min-w-0 flex-1 flex-col overflow-hidden">
          <TopBar />
          <main id="scroll-root" className="min-w-0 flex-1 overflow-y-auto overflow-x-hidden">
            <div className="w-full px-4 pb-[calc(var(--bottom-nav-h)+24px)] pt-[calc(var(--m-safe-top)+12px+var(--m-header-h)+20px)] md:px-8 md:pb-12 md:pt-6">
              <PageBoundary at={pathname}>
                <Suspense fallback={<ListSkeleton />}>
                  <Outlet />
                </Suspense>
              </PageBoundary>
            </div>
          </main>
          <div className="dock-scrim md:hidden" aria-hidden />
          <Dock />
        </div>
      </div>
      <UpdatePrompt />
    </ShellBarProvider>
  );
}
