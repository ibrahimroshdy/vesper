/**
 * A page that broke says so, with the bars still there to leave by. Mostly it is a page whose
 * files did not come: the hub is away, or it has a newer panel than this tab, and a reload
 * fetches that one.
 */
import { Component, type ReactNode } from "react";
import { Button } from "./ui/button";

/** The browsers' own words for a page's file that did not load. */
const LOST = /dynamically imported module|importing a module script|load chunk|preload css/i;

export const brokenWords = (e: unknown) =>
  e instanceof Error && LOST.test(e.message)
    ? "Can't reach the hub. Check the connection and try again."
    : "Something went wrong on this page. Reload it to try again.";

/** `at`: another address starts clean. */
export class PageBoundary extends Component<{ at: string; children: ReactNode }, { error: unknown; at: string }> {
  state: { error: unknown; at: string } = { error: null, at: this.props.at };
  static getDerivedStateFromError(error: unknown) {
    return { error };
  }
  static getDerivedStateFromProps(p: { at: string }, s: { at: string }) {
    return p.at === s.at ? null : { at: p.at, error: null };
  }
  render() {
    if (!this.state.error) return this.props.children;
    return (
      <div role="alert" className="grid justify-items-start gap-3 border-2 border-ink p-4">
        <p className="text-body text-ink">{brokenWords(this.state.error)}</p>
        {/* A lost file stays lost for this page load, so this is a reload and not a retry. */}
        <Button variant="secondary" small onClick={() => window.location.reload()}>
          Reload
        </Button>
      </div>
    );
  }
}
