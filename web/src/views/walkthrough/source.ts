import { createContext } from "preact";
import { useContext } from "preact/hooks";
import type { WalkthroughNumber, WorksiteKey } from "../../wire";

/** The walkthrough that a thing is in, which has its files and the code. */
export interface From {
  worksite: WorksiteKey;
  number: WalkthroughNumber;
}

export const FromContext = createContext<From | null>(null);

export function useFrom(): From {
  const from = useContext(FromContext);
  if (!from) throw new Error("A thing is drawn outside of a walkthrough.");
  return from;
}
