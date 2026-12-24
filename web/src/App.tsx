/**
 * Routes and the sign-in gate. Only the hub saying 401 sends the owner to /login, and they come
 * back to where they were. /display is not here: a browser screen is the hub's own small page
 * (crates/vesper-server/src/display_page), so it runs on TV browsers this bundle never would.
 */
import { QueryClientProvider, useQuery } from "@tanstack/react-query";
import { lazy, type ReactNode, Suspense, useEffect } from "react";
import { Navigate, Outlet, Route, Routes, useLocation, useNavigate } from "react-router-dom";
import { api, queryClient, SIGNED_OUT } from "./api";
import { PageBoundary } from "./components/page-boundary";
import { Shell } from "./components/shell";
import { ButtonLink } from "./components/ui/button";
import { ConfirmProvider } from "./components/ui/confirm";
import { EmptyState, ErrorState } from "./components/ui/states";
import { ToastProvider } from "./components/ui/toast";
import { movedPath } from "./lib/moved";
import { loginPath } from "./lib/next";
import { inPanel } from "./lib/where";
import LoginPage from "./pages/login";

const Screens = lazy(() => import("./pages/screens"));
const Screen = lazy(() => import("./pages/screen"));
const ScreenMirror = lazy(() => import("./pages/screen-mirror"));
const Layouts = lazy(() => import("./pages/layouts"));
const LayoutEditor = lazy(() => import("./pages/layout"));
const PageEditor = lazy(() => import("./pages/page"));
const History = lazy(() => import("./pages/history"));
const Templates = lazy(() => import("./pages/templates"));
const Settings = lazy(() => import("./pages/settings"));
const Messages = lazy(() => import("./pages/messages"));

function Gate() {
  const loc = useLocation();
  const navigate = useNavigate();
  const me = useQuery({ queryKey: ["me"], queryFn: () => api.me(), staleTime: Number.POSITIVE_INFINITY, retry: 1 });

  useEffect(() => {
    const out = () => {
      // Several reads at once each say so; the first has already left, and knows the way back.
      const at = inPanel(window.location.pathname);
      if (at === "/login") return;
      queryClient.setQueryData(["me"], false);
      navigate(loginPath(at, window.location.search), { replace: true });
    };
    window.addEventListener(SIGNED_OUT, out);
    return () => window.removeEventListener(SIGNED_OUT, out);
  }, [navigate]);

  if (me.isPending) return null;
  if (me.isError)
    return (
      <div className="mx-auto max-w-md p-6">
        <ErrorState error={me.error} onRetry={() => void me.refetch()} />
      </div>
    );
  if (!me.data) return <Navigate to={loginPath(loc.pathname, loc.search)} replace />;
  return <Outlet />;
}

/** `children`: what the documentation's demo adds (src/demo/). */
export default function App({ children }: { children?: ReactNode }) {
  return (
    <QueryClientProvider client={queryClient}>
      <ToastProvider>
        {children}
        <ConfirmProvider>
          <Suspense fallback={null}>
            <Routes>
              <Route path="/login" element={<LoginPage />} />
              <Route element={<Gate />}>
                <Route
                  path="/screens/:slug/mirror"
                  element={
                    <PageBoundary at="mirror">
                      <ScreenMirror />
                    </PageBoundary>
                  }
                />
                <Route element={<Shell />}>
                <Route path="/" element={<Navigate to="/screens" replace />} />
                <Route path="/screens" element={<Screens />} />
                <Route path="/screens/:slug" element={<Screen />} />
                <Route path="/layouts" element={<Layouts />} />
                <Route path="/layouts/:slug" element={<LayoutEditor />} />
                <Route path="/layouts/:slug/pages/:page" element={<PageEditor />} />
                <Route path="/templates" element={<Templates />} />
                <Route path="/messages" element={<Messages />} />
                <Route path="/history" element={<History />} />
                <Route path="/settings" element={<Settings />} />
                {/* Bookmarks from before 0.7, when a screen was a wall and a page a screen. */}
                <Route path="/walls" element={<Moved />} />
                <Route path="/walls/*" element={<Moved />} />
                <Route path="/layouts/:slug/screens/:page" element={<Moved />} />
                <Route path="*" element={<NotFound />} />
                </Route>
              </Route>
            </Routes>
          </Suspense>
        </ConfirmProvider>
      </ToastProvider>
    </QueryClientProvider>
  );
}

function Moved() {
  const { pathname, search, hash } = useLocation();
  return <Navigate to={movedPath(pathname) + search + hash} replace />;
}

function NotFound() {
  return (
    <EmptyState action={<ButtonLink to="/screens">Go to Screens</ButtonLink>}>There is no page here.</EmptyState>
  );
}
