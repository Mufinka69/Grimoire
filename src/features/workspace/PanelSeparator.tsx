import { useRef, type KeyboardEvent, type PointerEvent } from "react";

interface PanelSeparatorProps {
  panelId: string;
  label: string;
  side: "left" | "right";
  width: number;
  minimum: number;
  maximum: number;
  onResize(width: number): void;
}

export function PanelSeparator({
  panelId, label, side, width, minimum, maximum, onResize,
}: PanelSeparatorProps) {
  const drag = useRef<{ pointerId: number; x: number; width: number }>(null);
  const direction = side === "left" ? 1 : -1;

  function resize(nextWidth: number) {
    onResize(Math.max(minimum, Math.min(maximum, nextWidth)));
  }

  function handleKey(event: KeyboardEvent<HTMLDivElement>) {
    const step = event.shiftKey ? 48 : 16;
    switch (event.key) {
      case "ArrowLeft":
        resize(width - direction * step);
        break;
      case "ArrowRight":
        resize(width + direction * step);
        break;
      case "Home":
        resize(minimum);
        break;
      case "End":
        resize(maximum);
        break;
      default:
        return;
    }
    event.preventDefault();
  }

  function startDrag(event: PointerEvent<HTMLDivElement>) {
    if (event.button !== 0 || drag.current) return;
    event.preventDefault();
    event.currentTarget.focus();
    event.currentTarget.setPointerCapture(event.pointerId);
    drag.current = { pointerId: event.pointerId, x: event.clientX, width };
  }

  function moveDrag(event: PointerEvent<HTMLDivElement>) {
    const start = drag.current;
    if (start?.pointerId === event.pointerId) {
      resize(start.width + direction * (event.clientX - start.x));
    }
  }

  return (
    <div
      id={panelId.replace("-panel", "-separator")}
      className={`separator separator-${side}`}
      role="separator"
      aria-label={label}
      aria-orientation="vertical"
      aria-controls={panelId}
      aria-valuemin={minimum}
      aria-valuemax={maximum}
      aria-valuenow={width}
      aria-valuetext={`${width} px`}
      tabIndex={0}
      onKeyDown={handleKey}
      onPointerDown={startDrag}
      onPointerMove={moveDrag}
      onLostPointerCapture={() => { drag.current = null; }}
    />
  );
}
