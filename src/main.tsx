import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./styles/tokens.css";
import "./styles/global.css";
import "./styles/components.css";
import { ErrorBoundary } from "./components/ErrorBoundary";
import App from "./App";

// Guard against accidental anchor/link navigations leaving the local app shell
window.addEventListener(
  "click",
  (event) => {
    const target = event.target as HTMLElement | null;
    const anchor = target?.closest("a[href]") as HTMLAnchorElement | null;
    if (!anchor) return;
    const href = anchor.getAttribute("href") ?? "";
    if (!href || href === "#" || /^javascript:/i.test(href)) {
      event.preventDefault();
    }
  },
  true
);

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <ErrorBoundary>
      <App />
    </ErrorBoundary>
  </StrictMode>
);
