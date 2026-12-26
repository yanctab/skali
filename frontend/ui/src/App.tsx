import { BrowserRouter, Navigate, Route, Routes } from "react-router";
import { modules } from "virtual:skali-pages";
import { AccountPage } from "./AccountPage";
import { AdminOnly } from "./AdminOnly";
import { adminRoutes, firstAdminPage } from "./adminSections";
import { EditViewProvider } from "./editView";
import { LoginPage } from "./LoginPage";
import { NotFoundPage } from "./NotFoundPage";
import { SessionProvider } from "./session";
import { SetupPage } from "./SetupPage";
import { Shell } from "./Shell";
import { SiteNameProvider } from "./siteName";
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
      <SiteNameProvider>
        <EditViewProvider>
          <BrowserRouter>
            <Routes>
              <Route element={<Shell />}>
                {adminRoutes().map(({ path, page: Page, adminOnly }) => (
                  <Route
                    key={path}
                    path={path}
                    element={
                      adminOnly ? (
                        // One per address, so that each asks the server anew
                        <AdminOnly key={path}>
                          <Page />
                        </AdminOnly>
                      ) : (
                        <Page />
                      )
                    }
                  />
                ))}
                {/* The bare admin address opens the first admin page */}
                <Route path="/admin" element={<Navigate to={firstAdminPage()} replace />} />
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
        </EditViewProvider>
      </SiteNameProvider>
    </SessionProvider>
  );
}
