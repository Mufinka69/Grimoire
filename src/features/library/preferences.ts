import { useEffect, useState } from "react";

const prefix = "mathnotes.library.";
export function initialWidth() {
  try {
    const width = Number(localStorage.getItem(prefix + "width"));
    if (width >= 176 && width <= 400) return width;
  } catch { /* Storage can be disabled. */ }
  return 264;
}

export function rememberWidth(width: number) {
  try { localStorage.setItem(prefix + "width", String(width)); } catch { /* Session only. */ }
}

export function useIds(key: string) {
  const [values, setValues] = useState<string[]>(() => {
    try {
      const ids: unknown = JSON.parse(localStorage.getItem(prefix + key) ?? "[]");
      if (Array.isArray(ids) && ids.every(id => typeof id === "string")) return ids;
    } catch { /* Ignore damaged preferences. */ }
    return [];
  });
  useEffect(() => {
    try { localStorage.setItem(prefix + key, JSON.stringify(values)); } catch { /* Session only. */ }
  }, [key, values]);
  return [values, setValues] as const;
}
