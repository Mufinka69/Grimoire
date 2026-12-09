import { useSyncExternalStore } from "react";

function subscribe(onResize: () => void) {
  window.addEventListener("resize", onResize);
  return () => window.removeEventListener("resize", onResize);
}

function getWidth() {
  return document.documentElement.clientWidth;
}

export function useWorkspaceWidth() {
  return useSyncExternalStore(subscribe, getWidth);
}
