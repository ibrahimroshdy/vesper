/** The documentation's demo: the panel as it is, on a hub in this page (`hub-fetch.ts`). */
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { BrowserRouter } from "react-router-dom";
import App from "../App";
import { watchSystemTheme } from "../lib/theme";
import "../index.css";
import { DemoNotice } from "./notice";

watchSystemTheme();

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <BrowserRouter basename={import.meta.env.BASE_URL}>
      <App>
        <DemoNotice />
      </App>
    </BrowserRouter>
  </StrictMode>,
);
