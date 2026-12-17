/**
 * A list as chips you hold to move (spec A2: `list<T>`, "reorderable chips, long-press drag"; the
 * Symbol mockup's board). The same touch rules as the rotation: a finger holds still
 * 300 ms to lift, a mouse lifts after 6 px, the keyboard lifts with Space and moves with the
 * arrows in reading order. Each chip has its own remove button.
 */
import {
  closestCenter,
  DndContext,
  type DragEndEvent,
  KeyboardCode,
  type KeyboardCoordinateGetter,
  KeyboardSensor,
  PointerSensor,
  type PointerSensorOptions,
  TouchSensor,
  useDraggable,
  useDroppable,
  useSensor,
  useSensors,
} from "@dnd-kit/core";
import type { PointerEvent as ReactPointerEvent } from "react";
import { dragEnded, dragStarted } from "../../lib/drag";
import { cn } from "../../lib/utils";
import { Close } from "../icons";

export class MouseOnly extends PointerSensor {
  static activators = [
    {
      eventName: "onPointerDown" as const,
      handler: ({ nativeEvent: e }: ReactPointerEvent, { onActivation }: PointerSensorOptions) => {
        if (!e.isPrimary || e.button !== 0 || e.pointerType === "touch") return false;
        onActivation?.({ event: e });
        return true;
      },
    },
  ];
}

/** Arrows go to the item before or after, in reading order (rows, then left to right). */
export const readingOrder: KeyboardCoordinateGetter = (event, { context }) => {
  const fwd = event.code === KeyboardCode.Right || event.code === KeyboardCode.Down;
  const back = event.code === KeyboardCode.Left || event.code === KeyboardCode.Up;
  if (!fwd && !back) return undefined;
  event.preventDefault();
  const { droppableRects, collisionRect } = context;
  if (!collisionRect) return undefined;
  const rects = [...droppableRects.values()].sort((a, b) => Math.round(a.top - b.top) || a.left - b.left);
  const cx = collisionRect.left + collisionRect.width / 2;
  const cy = collisionRect.top + collisionRect.height / 2;
  let at = 0;
  let best = Number.POSITIVE_INFINITY;
  rects.forEach((r, i) => {
    const d = Math.hypot(r.left + r.width / 2 - cx, r.top + r.height / 2 - cy);
    if (d < best) {
      best = d;
      at = i;
    }
  });
  const t = rects[at + (fwd ? 1 : -1)];
  return t ? { x: t.left + (t.width - collisionRect.width) / 2, y: t.top + (t.height - collisionRect.height) / 2 } : undefined;
};

export interface ChipItem {
  id: string;
  label: string;
}

export function SortableChips({
  items,
  label,
  onMove,
  onRemove,
}: {
  items: ChipItem[];
  /** The list's accessible name ("MARKETS board"). */
  label: string;
  onMove: (from: number, to: number) => void;
  onRemove: (id: string) => void;
}) {
  const sensors = useSensors(
    useSensor(MouseOnly, { activationConstraint: { distance: 6 } }),
    useSensor(TouchSensor, { activationConstraint: { delay: 300, tolerance: 8 } }),
    useSensor(KeyboardSensor, { coordinateGetter: readingOrder }),
  );
  const name = (id: string) => items.find((i) => i.id === id)?.label ?? id;
  const onEnd = (e: DragEndEvent) => {
    dragEnded();
    if (!e.over) return;
    const from = items.findIndex((i) => i.id === e.active.id);
    const to = items.findIndex((i) => i.id === e.over!.id);
    if (from >= 0 && to >= 0 && from !== to) onMove(from, to);
  };
  return (
    <DndContext
      sensors={sensors}
      collisionDetection={closestCenter}
      onDragStart={(e) => {
        dragStarted();
        if ((e.activatorEvent as TouchEvent).touches) navigator.vibrate?.(12);
      }}
      onDragEnd={onEnd}
      onDragCancel={() => dragEnded()}
      accessibility={{
        announcements: {
          onDragStart: ({ active }) => `Picked up ${name(String(active.id))}.`,
          onDragOver: ({ active, over }) => (over ? `${name(String(active.id))} is over ${name(String(over.id))}.` : ""),
          onDragEnd: ({ active, over }) => (over ? `${name(String(active.id))} dropped at ${name(String(over.id))}.` : "Put back."),
          onDragCancel: ({ active }) => `${name(String(active.id))} put back.`,
        },
        screenReaderInstructions: { draggable: "Press Space to lift. Arrow keys move it. Space drops, Escape puts it back." },
      }}
    >
      <ol aria-label={label} className="flex flex-wrap gap-1.5">
        {items.map((it) => (
          <SortableChip key={it.id} item={it} onRemove={() => onRemove(it.id)} />
        ))}
      </ol>
    </DndContext>
  );
}

function SortableChip({ item, onRemove }: { item: ChipItem; onRemove: () => void }) {
  const drag = useDraggable({ id: item.id });
  const drop = useDroppable({ id: item.id });
  const t = drag.transform;
  return (
    <li
      ref={drop.setNodeRef}
      data-chip={item.id}
      className={cn(
        "relative flex min-h-[40px] items-stretch bg-black text-white max-md:min-h-[44px]",
        drop.isOver && !drag.isDragging && "outline outline-[3px] outline-offset-1 outline-accent",
        drag.isDragging && "z-bar",
      )}
      style={t ? { transform: `translate3d(${Math.round(t.x)}px, ${Math.round(t.y)}px, 0)` } : undefined}
    >
      <span
        ref={drag.setNodeRef}
        {...drag.listeners}
        {...drag.attributes}
        aria-label={`Move ${item.label}`}
        aria-roledescription="sortable"
        className="flex cursor-grab touch-none select-none items-center pl-3 pr-1 text-small font-black active:cursor-grabbing"
      >
        {item.label}
      </span>
      <button
        type="button"
        aria-label={`Remove ${item.label}`}
        onClick={onRemove}
        className="press flex w-10 items-center justify-center text-white max-md:w-11 hover:bg-white/15"
      >
        <Close className="h-4 w-4" />
      </button>
    </li>
  );
}
