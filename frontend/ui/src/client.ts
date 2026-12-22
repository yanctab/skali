import { createClient } from "@skali/client";

// An ended session, on any page: to login and then back to that page. The page
// is loaded anew, so nothing is left of what the member saw.
function logInAgain() {
  const { pathname, search, hash } = window.location;
  window.location.replace(`/login?next=${encodeURIComponent(pathname + search + hash)}`);
}

// Looked up at each request, so that modules which import the client also load
// outside a browser, as in unit tests
const fetch: typeof window.fetch = (input, init) => window.fetch(input, init);

export const client = createClient(fetch, logInAgain);

/** The client of one tile page, which hears of a read it may not make. */
export function pageClient(onNotPermitted: () => void) {
  return createClient(fetch, logInAgain, onNotPermitted);
}
