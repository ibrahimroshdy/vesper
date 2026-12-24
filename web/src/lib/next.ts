/**
 * Where sign-in sends the owner back to. The gate sends `/login?next=<page and query>` so a
 * scanned claim link (`/screens?claim=CODE`) still opens the claim sheet with its code after
 * signing in. Only a path on this panel is accepted: anything that could name another site
 * (a scheme, `//host`, a backslash a browser reads as a slash, control characters) is refused
 * and the owner lands on Screens. That is the whole defence against an open redirect.
 */
export const HOME = "/screens";

export function safeNext(next: string | null | undefined): string {
  if (!next || !next.startsWith("/") || next.startsWith("//")) return HOME;
  // A backslash (raw or escaped) or a control character: browsers fold these into "//host".
  if (/[\\\u0000-\u001f\u007f]|%5c/i.test(next)) return HOME;
  const base = "https://panel.invalid";
  let url: URL;
  try {
    url = new URL(next, base);
  } catch {
    return HOME;
  }
  if (url.origin !== base) return HOME;
  if (url.pathname === "/login" || url.pathname.startsWith("/login/")) return HOME;
  return `${url.pathname}${url.search}${url.hash}`;
}

/** The sign-in page's address for a page the gate turned away (path and query kept). */
export function loginPath(pathname: string, search: string): string {
  return `/login?next=${encodeURIComponent(pathname + search)}`;
}
