import { createPortal } from "react-dom";
import { useEffect, useLayoutEffect, useRef, type ReactNode } from "react";
import { X } from "lucide-react";
import { dismissOtherMenus, onDismissMenus } from "../workspace/menuBus";
import type { Menu } from "./LibraryTree";

export function LibraryDialog({ title, children, close, menu, locked }: {
  title: string; children: ReactNode; close(restoreFocus?: boolean): void; menu?: Menu; locked?: boolean;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const closeRef = useRef(close);
  const backdropDown = useRef(false);
  useLayoutEffect(() => { closeRef.current = close; });

  useLayoutEffect(() => {
    const node = ref.current!;
    const source = menu ? "library-menu" : "library-dialog";
    dismissOtherMenus(source);
    if (menu) {
      if (!node.open) node.show();
      node.style.left = Math.max(4, Math.min(menu.x, innerWidth - node.offsetWidth - 8)) + "px";
      node.style.top = Math.max(4, Math.min(menu.y, innerHeight - node.offsetHeight - 8)) + "px";
      node.querySelector<HTMLButtonElement>("button")?.focus();
    } else {
      if (!node.open) node.showModal();
      const input = node.querySelector<HTMLInputElement>("input[type=text]");
      input?.focus();
      input?.select();
    }
    return () => { if (node.open) node.close(); };
  }, [menu]);

  useEffect(() => {
    if (!menu) return;
    const node = ref.current;
    const stopBus = onDismissMenus("library-menu", () => closeRef.current(false));
    function onPointerDown(event: PointerEvent) {
      if (node && node.open && event.target instanceof Node && !node.contains(event.target)) {
        closeRef.current(false);
      }
    }
    function onFocusIn(event: FocusEvent) {
      if (node && node.open && event.target instanceof Node && !node.contains(event.target)) {
        closeRef.current(false);
      }
    }
    function onKeyDown(event: KeyboardEvent) {
      if (node && node.open && event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        closeRef.current(true);
      }
    }
    function onDismiss() {
      if (node && node.open) closeRef.current(false);
    }
    window.addEventListener("pointerdown", onPointerDown, true);
    window.addEventListener("focusin", onFocusIn, true);
    window.addEventListener("keydown", onKeyDown, true);
    window.addEventListener("blur", onDismiss);
    window.addEventListener("resize", onDismiss);
    return () => {
      stopBus();
      window.removeEventListener("pointerdown", onPointerDown, true);
      window.removeEventListener("focusin", onFocusIn, true);
      window.removeEventListener("keydown", onKeyDown, true);
      window.removeEventListener("blur", onDismiss);
      window.removeEventListener("resize", onDismiss);
    };
  }, [menu]);

  return createPortal(<dialog ref={ref} className={menu ? "library-menu" : "library-dialog"} aria-label={title}
    onPointerDown={event => { backdropDown.current = !menu && event.target === ref.current; }}
    onClick={event => {
      if (!menu && backdropDown.current && event.target === ref.current && !locked) close(true);
      backdropDown.current = false;
    }}
    onCancel={event => { event.preventDefault(); close(true); }}
    onKeyDown={event => {
      if (event.key === "Escape") { event.preventDefault(); close(true); }
      if (!menu || !["ArrowDown", "ArrowUp", "Home", "End"].includes(event.key)) return;
      event.preventDefault();
      const buttons = Array.from(ref.current!.querySelectorAll("button"));
      const i = buttons.indexOf(document.activeElement as HTMLButtonElement);
      buttons[event.key === "Home" ? 0 : event.key === "End" ? buttons.length - 1 :
        (i + (event.key === "ArrowDown" ? 1 : -1) + buttons.length) % buttons.length]?.focus();
    }}>
    {menu ? <div role="menu" aria-label={title}>{children}</div> : <>
      <header className="library-dialog-header">
        <h3>{title}</h3>
        <button type="button" className="dialog-close-btn" disabled={locked} aria-label="Zamknij" title="Zamknij (Esc)"
          onClick={() => close(true)}><X size={16} aria-hidden="true" /></button>
      </header>
      {children}
    </>}
  </dialog>, document.body);
}
