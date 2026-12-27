import { useCallback, useState } from "preact/hooks";
import type { WorksiteKey } from "./wire";

/** Whether something was chosen, under a name. This browser remembers it, unless it refuses storage. */
export function useKept(name: string): [boolean, (chosen: boolean) => void] {
  const [chosen, setChosen] = useState(() => {
    try {
      return localStorage.getItem(name) !== null;
    } catch {
      return false;
    }
  });
  const change = useCallback(
    (next: boolean) => {
      setChosen(next);
      try {
        if (next) localStorage.setItem(name, "1");
        else localStorage.removeItem(name);
      } catch {
        // It stays as it is on this page.
      }
    },
    [name],
  );
  return [chosen, change];
}

/** Whether a category of the sidebar is folded. */
export const useFolded = (worksite: WorksiteKey) => useKept(`hopper:folded:${worksite}`);
