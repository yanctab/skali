// The build check of the tile frontend contract (ADR 0014, section 4):
// a tile's pages against the routes its backend declares.
/* eslint-disable skali/page-texts -- what the build says to a developer */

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

/** The shell's own page routes. */
const SHELL_ROUTES = ["/login", "/setup", "/account"];
/** The admin pages' address: it and every route under it are the shell's. */
const ADMIN_ROUTE = "/admin";

function isShells(route: string): boolean {
  return (
    SHELL_ROUTES.includes(route) || route === ADMIN_ROUTE || route.startsWith(`${ADMIN_ROUTE}/`)
  );
}

/** Page routes that a tile may not declare: taken by another tile or by the shell. */
function clashes(described: DescribedModule[]): string[] {
  const owners = new Map<string, string>();
  return described
    .flatMap(({ tiles }) => tiles)
    .flatMap(({ id, route }) => {
      if (!route) return [];
      if (isShells(route)) {
        return [`tile '${id}' declares the page route '${route}', which is the shell's`];
      }
      const owner = owners.get(route);
      owners.set(route, id);
      return owner ? [`tiles '${owner}' and '${id}' both declare the page route '${route}'`] : [];
    });
}

/** What is wrong, one line each; nothing when pages and routes match. */
export function pageProblems(described: DescribedModule[], registry: RegisteredPages[]): string[] {
  const mismatches = registry.flatMap(({ moduleId, pages }) => {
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
  return [...clashes(described), ...mismatches];
}

/** The languages that only one of the server and the kit knows, one line each. */
export function languageProblems(server: readonly string[], kit: readonly string[]): string[] {
  const only = (knows: string, its: readonly string[], lacks: string, theirs: readonly string[]) =>
    its
      .filter((code) => !theirs.includes(code))
      .map((code) => `the ${knows} knows the language '${code}', which the ${lacks} does not`);
  return [...only("server", server, "kit", kit), ...only("kit", kit, "server", server)];
}
