import { trackTouch } from "@skali/kit";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";

/** Draws the app. Loaded by `main.tsx` once the language is known. */
export function draw() {
  trackTouch(document.documentElement);
  createRoot(document.getElementById("root")!).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}
