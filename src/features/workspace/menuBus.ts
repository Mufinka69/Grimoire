const DISMISS_MENUS_EVENT = "mathnotes:dismiss-menus";

export function dismissOtherMenus(source: string) {
  window.dispatchEvent(new CustomEvent<string>(DISMISS_MENUS_EVENT, { detail: source }));
}

export function onDismissMenus(source: string, handler: () => void) {
  function listener(event: Event) {
    const detail = (event as CustomEvent<string>).detail;
    if (detail !== source) handler();
  }
  window.addEventListener(DISMISS_MENUS_EVENT, listener);
  return () => window.removeEventListener(DISMISS_MENUS_EVENT, listener);
}
