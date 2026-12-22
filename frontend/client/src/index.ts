// The only way the frontend talks to the server. The types are written by
// hand and match the server's JSON (ADR 0013).

export type TileState = "available" | "login_required" | "not_permitted";

export interface PanelTile {
  id: string;
  module: string;
  title: string;
  description: string;
  icon: string;
  route: string | null;
  state: TileState;
  enabled: boolean;
}

export interface Panel {
  tiles: PanelTile[];
}

export interface Client {
  /** Every tile the visitor may see, with its state. */
  panel(): Promise<Panel>;
}

export function createClient(fetch: typeof globalThis.fetch): Client {
  async function get<T>(path: string): Promise<T> {
    const response = await fetch(path);
    if (!response.ok) {
      throw new Error(`GET ${path} answered ${response.status}`);
    }
    return (await response.json()) as T;
  }

  return {
    panel: () => get<Panel>("/api/panel"),
  };
}
