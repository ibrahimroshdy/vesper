/**
 * In place of a hub picture that failed to come: says so, with Retry. Inside a link (a
 * filmstrip thumbnail) Retry fetches again and does not follow the link.
 */
import { PlainButton } from "./ui/button";

export function PictureFailed({ onRetry }: { onRetry: () => void }) {
  return (
    <span className="absolute inset-0 flex flex-col items-center justify-center gap-1.5 bg-black p-2 text-center">
      <span className="text-small font-bold text-white">Could not draw this</span>
      <PlainButton
        onClick={(e) => {
          e.preventDefault();
          e.stopPropagation();
          onRetry();
        }}
        className="border-2 border-white px-3 py-1 text-small font-bold text-white hover:bg-white/10"
      >
        Retry
      </PlainButton>
    </span>
  );
}
