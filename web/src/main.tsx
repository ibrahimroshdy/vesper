import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { BrowserRouter } from "react-router-dom";
import App from "./App";
import { registerWorker } from "./lib/sw";
import { watchSystemTheme } from "./lib/theme";
import "./index.css";

watchSystemTheme();

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <BrowserRouter>
      <App />
    </BrowserRouter>
  </StrictMode>,
);

// The shell-only service worker, in a built panel only (it would fight Vite's dev server).
// /api is never cached; see public/sw.js. A new build waits for the owner's Reload.
if (import.meta.env.PROD) registerWorker();
