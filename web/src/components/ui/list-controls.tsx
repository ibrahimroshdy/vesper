/**
 * The list standard: every list has search, filter, group and pagination, all in the URL
 * (lib/useUrlState `useListState`), even while there is one item.
 */
import type { ReactNode } from "react";
import { PAGE_SIZE } from "../../api/types";
import { cn, plural } from "../../lib/utils";
import { ChevronLeft, ChevronRight } from "../icons";
import { IconButton } from "./button";
import { SearchField } from "./field";

export function ListBar({
  search,
  onSearch,
  searchLabel,
  children,
  className,
}: {
  search: string;
  onSearch: (q: string) => void;
  searchLabel: string;
  /** Filter and group controls. */
  children?: ReactNode;
  className?: string;
}) {
  return (
    <div className={cn("grid gap-3 md:flex md:flex-wrap md:items-end", className)}>
      <SearchField value={search} onChange={onSearch} label={searchLabel} className="md:w-72" />
      {children}
    </div>
  );
}

export function Pager({
  page,
  total,
  onPage,
  noun,
}: {
  page: number;
  total: number;
  onPage: (p: number) => void;
  /** "screens": the words say "1 screen", or "21 to 40 of 52 screens". */
  noun: string;
}) {
  const pages = Math.max(1, Math.ceil(total / PAGE_SIZE));
  const from = total === 0 ? 0 : (page - 1) * PAGE_SIZE + 1;
  const to = Math.min(total, page * PAGE_SIZE);
  return (
    <nav aria-label="Pages" className="flex flex-wrap items-center justify-between gap-2">
      <p className="text-small text-mute">
        {total === 0 ? `No ${noun}` : pages === 1 ? plural(total, noun.replace(/s$/, "")) : `${from} to ${to} of ${total} ${noun}`}
      </p>
      {pages > 1 && (
        <div className="flex items-center gap-1">
          <IconButton label="Previous page" disabled={page <= 1} onClick={() => onPage(page - 1)}>
            <ChevronLeft />
          </IconButton>
          <span className="text-small font-bold">
            Page {page} of {pages}
          </span>
          <IconButton label="Next page" disabled={page >= pages} onClick={() => onPage(page + 1)}>
            <ChevronRight />
          </IconButton>
        </div>
      )}
    </nav>
  );
}
