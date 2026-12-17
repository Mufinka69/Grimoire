import { createPortal } from "react-dom";
import { useLayoutEffect, useRef, type ReactNode } from "react";
import type { Menu } from "./LibraryTree";

export function LibraryDialog({ title, children, close, menu }: {
  title: string; children: ReactNode; close(): void; menu?: Menu;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  useLayoutEffect(() => {
    const node = ref.current!;
    node.showModal();
    if (menu) {
      node.style.left = Math.max(4, Math.min(menu.x, innerWidth - node.offsetWidth - 8)) + "px";
      node.style.top = Math.max(4, Math.min(menu.y, innerHeight - node.offsetHeight - 8)) + "px";
    }
    const input = node.querySelector<HTMLInputElement>("input[type=text]");
    input?.focus();
    input?.select();
    return () => node.close();
  }, [menu]);
  return createPortal(<dialog ref={ref} className={menu ? "library-menu" : "library-dialog"} aria-label={title}
    onClick={event => { if (menu && event.target === ref.current) close(); }}
    onCancel={event => { event.preventDefault(); close(); }}
    onKeyDown={event => {
      if (event.key === "Escape") { event.preventDefault(); close(); }
      if (!menu || !["ArrowDown", "ArrowUp", "Home", "End"].includes(event.key)) return;
      event.preventDefault();
      const buttons = Array.from(ref.current!.querySelectorAll("button"));
      const i = buttons.indexOf(document.activeElement as HTMLButtonElement);
      buttons[event.key === "Home" ? 0 : event.key === "End" ? buttons.length - 1 :
        (i + (event.key === "ArrowDown" ? 1 : -1) + buttons.length) % buttons.length]?.focus();
    }}>
    {menu ? <div role="menu" aria-label={title}>{children}</div> : <><h3>{title}</h3>{children}</>}
  </dialog>, document.body);
}
