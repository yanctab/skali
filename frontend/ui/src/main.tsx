import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { client } from "./client";
import "./styles.css";
import { applyTheme } from "./theme";
import { themeFirst } from "./themeFirst";

void themeFirst(client.theme, (stored) => {
  applyTheme(document.documentElement, stored);
  createRoot(document.getElementById("root")!).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
});
