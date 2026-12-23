import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "../shared/styles/extension.css";
import { BlockedApp } from "./BlockedApp";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <BlockedApp />
  </StrictMode>
);
