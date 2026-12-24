/** Where a panel address from before 0.7 is now: walls became screens, and a layout's screens its pages. */
export function movedPath(path: string): string {
  return path.replace(/^\/walls(?=\/|$)/, "/screens").replace(/^(\/layouts\/[^/]+)\/screens\//, "$1/pages/");
}
