import { BrowserRouter, Route, Routes } from "react-router";
import { NotFoundPage } from "./NotFoundPage";
import { PanelPage } from "./PanelPage";
import { Shell } from "./Shell";

export function App() {
  return (
    <BrowserRouter>
      <Routes>
        <Route element={<Shell />}>
          <Route path="/" element={<PanelPage />} />
          <Route path="*" element={<NotFoundPage />} />
        </Route>
      </Routes>
    </BrowserRouter>
  );
}
