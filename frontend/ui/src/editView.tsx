// Whether the panel's edit view is on, shared by the menu and the panel. Held
// by the page only, so that it is off after every page load (ADR 0015, 0021).

import { createContext, useContext, useState, type ReactNode } from "react";

interface EditView {
  editing: boolean;
  setEditing(on: boolean): void;
}

const EditViewContext = createContext<EditView | null>(null);

export function EditViewProvider({ children }: { children: ReactNode }) {
  const [editing, setEditing] = useState(false);
  return <EditViewContext value={{ editing, setEditing }}>{children}</EditViewContext>;
}

export function useEditView(): EditView {
  const editView = useContext(EditViewContext);
  if (editView === null) {
    throw new Error("useEditView is for inside an EditViewProvider");
  }
  return editView;
}
