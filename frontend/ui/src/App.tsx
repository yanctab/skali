import { BrowserRouter, Route, Routes } from "react-router";
import { modules } from "virtual:skali-pages";
import { AccountPage } from "./AccountPage";
import { adminRoutes } from "./adminSections";
import { LoginPage } from "./LoginPage";
import { NotFoundPage } from "./NotFoundPage";
import { SessionProvider } from "./session";
import { SetupPage } from "./SetupPage";
import { Shell } from "./Shell";
import { TilePage } from "./TilePage";

// A declared route without a page opens the not found page
const tilePages = modules.flatMap(({ moduleId, tiles, pages }) =>
  tiles
    .filter(({ route }) => route in pages)
    .map(({ tileId, route }) => ({ moduleId, tileId, route, Page: pages[route] })),
);

export function App() {
  return (
    <SessionProvider>
      <BrowserRouter>
        <Routes>
          <Route element={<Shell />}>
            {adminRoutes().map(({ path, page: Page }) => (
              <Route key={path} path={path} element={<Page />} />
            ))}
            <Route path="/login" element={<LoginPage />} />
            <Route path="/setup" element={<SetupPage />} />
            <Route path="/account" element={<AccountPage />} />
            {tilePages.map(({ route, ...page }) => (
              <Route key={route} path={route} element={<TilePage {...page} />} />
            ))}
            <Route path="*" element={<NotFoundPage />} />
          </Route>
        </Routes>
      </BrowserRouter>
    </SessionProvider>
  );
}
