import { BrowserRouter, Route, Routes } from "react-router";
import { NotFoundPage } from "./NotFoundPage";
import { PanelPage } from "./PanelPage";

export function App() {
  return (
    <BrowserRouter>
      <Routes>
        <Route path="/" element={<PanelPage />} />
        <Route path="*" element={<NotFoundPage />} />
      </Routes>
    </BrowserRouter>
  );
}
