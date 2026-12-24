/** A screen's mirror, full screen, nothing else: the picture on black, Back in a corner. */
import { Link, useParams } from "react-router-dom";
import { api, useScreen } from "../api";
import { ChevronLeft } from "../components/icons";
import { LivePicture } from "../components/mirror";
import { displaySize } from "../lib/display-fit";

export default function ScreenMirrorPage() {
  const { slug = "" } = useParams();
  const screen = useScreen(slug);
  const p = screen.data ? displaySize(screen.data) : undefined;
  return (
    <main className="fixed inset-0 flex items-center justify-center bg-black">
      <div className="w-full" style={{ maxWidth: p ? `calc(100dvh * ${p.width} / ${p.height})` : undefined }}>
        <LivePicture fetcher={() => api.mirror(slug)} alt={`What ${screen.data?.name ?? "the screen"} shows now`} width={p?.width} height={p?.height} deps={[slug]} />
      </div>
      <Link
        to={`/screens/${encodeURIComponent(slug)}`}
        aria-label="Back"
        className="press absolute left-[calc(env(safe-area-inset-left)+12px)] top-[calc(env(safe-area-inset-top)+12px)] flex h-11 w-11 items-center justify-center bg-black text-white"
      >
        <ChevronLeft />
      </Link>
    </main>
  );
}
