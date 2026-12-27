// What runs first. It loads neither the kit's index nor a page: they may ask
// for a text, and the language is not known yet.
import { client } from "./client";
import "./styles.css";
import { applyTheme } from "./theme";
import { themeFirst } from "./themeFirst";

const root = document.documentElement;

void themeFirst(
  root,
  client.theme,
  (stored) => applyTheme(root, stored),
  () => import("./start"),
);
