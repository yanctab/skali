/** Stands for skali's own origin: the address is only compared with it. */
const here = "http://skali.invalid";

/**
 * Where to go after login: the `next` of the login address when it is an
 * address inside skali, else the panel. Anyone can write that link, so it is
 * read the way the browser reads it.
 */
export function returnAddress(next: string | null): string {
  if (next === null || !next.startsWith("/")) {
    return "/";
  }
  const url = new URL(next, here);
  // A path that starts with two slashes names another host
  if (url.origin !== here || url.pathname.startsWith("//")) {
    return "/";
  }
  return url.pathname + url.search + url.hash;
}
