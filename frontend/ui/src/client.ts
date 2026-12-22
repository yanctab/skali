import { createClient } from "@skali/client";

// An ended session, on any page: to login and then back to that page. The page
// is loaded anew, so nothing is left of what the member saw.
function logInAgain() {
  const { pathname, search, hash } = window.location;
  window.location.replace(`/login?next=${encodeURIComponent(pathname + search + hash)}`);
}

export const client = createClient(window.fetch.bind(window), logInAgain);
