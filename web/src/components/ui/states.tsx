/**
 * What a surface shows when it has nothing to show. EmptyState: one sentence and the one
 * action that fills it. ErrorState: every failure through one message mapping, with Retry.
 * Loading is Skeleton, and only Skeleton.
 */
import type { ReactNode } from "react";
import { errorMessage } from "../../lib/errors";
import { Alert } from "../icons";
import { Button } from "./button";

export function EmptyState({ children, action }: { children: ReactNode; action?: ReactNode }) {
  return (
    <div className="grid justify-items-start gap-3 border-2 border-dashed border-ink/40 p-4">
      <p className="text-body text-ink">{children}</p>
      {action}
    </div>
  );
}

export function ErrorState({ error, onRetry }: { error: unknown; onRetry?: () => void }) {
  return (
    <div role="alert" className="flex items-start gap-3 border-2 border-ink p-4">
      <Alert className="mt-0.5 h-5 w-5 shrink-0 text-hot" />
      <div className="grid min-w-0 flex-1 justify-items-start gap-3">
        <p className="text-body text-ink">{errorMessage(error)}</p>
        {onRetry && (
          <Button variant="secondary" small onClick={onRetry}>
            Try again
          </Button>
        )}
      </div>
    </div>
  );
}
