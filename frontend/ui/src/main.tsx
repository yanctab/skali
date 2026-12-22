import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { PanelPage } from "./PanelPage";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <PanelPage />
  </StrictMode>,
);
