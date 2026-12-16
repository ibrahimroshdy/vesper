/**
 * What a picture the hub draws shows: the picture once there is one (a failed refresh keeps
 * it), "could not draw this" with Retry when it failed and there is none, the skeleton only
 * while it is on its way. A failed picture used to pulse as a skeleton forever.
 */
export type PictureView = "image" | "failed" | "loading";

export function pictureView(p: { url: string | null; failed: boolean }): PictureView {
  if (p.url) return "image";
  return p.failed ? "failed" : "loading";
}
