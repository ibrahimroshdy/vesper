/**
 * Routes and the sign-in gate. Only the hub saying 401 sends the owner to /login, and they come
 * back to where they were. /display is not here: a browser wall is the hub's own small page
 * (crates/vesper-server/src/wall_page), so it runs on TV browsers this bundle never would.
 */
import { QueryClientProvider, useQuery } from "@tanstack/react-query";
import { lazy, Suspense, useEffect } from "react";
import { Navigate, Outlet, Route, Routes, useLocation, useNavigate } from "react-router-dom";
import { api, queryClient, SIGNED_OUT } from "./api";
import { PageBoundary } from "./components/page-boundary";
import { Shell } from "./components/shell";
import { ButtonLink } from "./components/ui/button";
import { ConfirmProvider } from "./components/ui/confirm";
import { EmptyState, ErrorState } from "./components/ui/states";
import { ToastProvider } from "./components/ui/toast";
import { loginPath } from "./lib/next";
import LoginPage from "./pages/login";

const Walls = lazy(() => import("./pages/walls"));
const Wall = lazy(() => import("./pages/wall"));
const WallMirror = lazy(() => import("./pages/wall-mirror"));
const Layouts = lazy(() => import("./pages/layouts"));
const LayoutEditor = lazy(() => import("./pages/layout"));
const ScreenEditor = lazy(() => import("./pages/screen"));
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
      if (window.location.pathname === "/login") return;
      queryClient.setQueryData(["me"], false);
      navigate(loginPath(window.location.pathname, window.location.search), { replace: true });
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

export default function App() {
  return (
    <QueryClientProvider client={queryClient}>
      <ToastProvider>
        <ConfirmProvider>
          <Suspense fallback={null}>
            <Routes>
              <Route path="/login" element={<LoginPage />} />
              <Route element={<Gate />}>
                <Route
                  path="/walls/:slug/mirror"
                  element={
                    <PageBoundary at="mirror">
                      <WallMirror />
                    </PageBoundary>
                  }
                />
                <Route element={<Shell />}>
                <Route path="/" element={<Navigate to="/walls" replace />} />
                <Route path="/walls" element={<Walls />} />
                <Route path="/walls/:slug" element={<Wall />} />
                <Route path="/layouts" element={<Layouts />} />
                <Route path="/layouts/:slug" element={<LayoutEditor />} />
                <Route path="/layouts/:slug/screens/:screen" element={<ScreenEditor />} />
                <Route path="/templates" element={<Templates />} />
                <Route path="/messages" element={<Messages />} />
                <Route path="/history" element={<History />} />
                <Route path="/settings" element={<Settings />} />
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

function NotFound() {
  return (
    <EmptyState action={<ButtonLink to="/walls">Go to Walls</ButtonLink>}>There is no page here.</EmptyState>
  );
}
