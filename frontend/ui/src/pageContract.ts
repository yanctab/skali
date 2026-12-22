// The build check of the tile frontend contract (ADR 0014, section 4):
// a tile's pages against the routes its backend declares.

/** A module as `describe --json` gives it, as far as the check reads it. */
export interface DescribedModule {
  id: string;
  tiles: { id: string; route?: string | null }[];
}

/** A module of the page registry: one whose tile has a frontend folder. */
export interface RegisteredPages {
  moduleId: string;
  pages: Record<string, unknown>;
}

/** What is wrong, one line each; nothing when pages and routes match. */
export function pageProblems(described: DescribedModule[], registry: RegisteredPages[]): string[] {
  return registry.flatMap(({ moduleId, pages }) => {
    const declared = described
      .filter(({ id }) => id === moduleId)
      .flatMap(({ tiles }) => tiles.flatMap(({ route }) => route ?? []));
    const exported = Object.keys(pages);
    const undeclared = exported
      .filter((route) => !declared.includes(route))
      .map(
        (route) =>
          `tile '${moduleId}' exports a page for '${route}', a route its backend does not declare`,
      );
    const missing = declared
      .filter((route) => !exported.includes(route))
      .map(
        (route) => `tile '${moduleId}' has no page for '${route}', a route its backend declares`,
      );
    return [...undeclared, ...missing];
  });
}
