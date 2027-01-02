import { createContext } from "preact";
import { useContext } from "preact/hooks";
import type { Where } from "../../walkthrough/comments";
import type { Place, WalkthroughNumber, WorksiteKey } from "../../wire";

/** The walkthrough that a thing is in, which has its files and the code. */
export interface From {
  worksite: WorksiteKey;
  number: WalkthroughNumber;
  /** Where comments go that are not a walkthrough's. */
  own?: {
    keep: (place: Place, text: string) => Promise<void>;
    edit: (number: number, text: string) => Promise<void>;
    remove: (number: number) => Promise<void>;
    /** Sends all that wait at once. */
    now: { name: string; run: () => Promise<void> };
    /** What the field asks for. */
    asks: string;
  };
}

export const FromContext = createContext<From | null>(null);

export function useFrom(): From {
  const from = useContext(FromContext);
  if (!from) throw new Error("A thing is drawn outside of a walkthrough.");
  return from;
}

/** Where the thing stands that is being drawn. */
export const WhereContext = createContext<Where | null>(null);

export function useWhere(): Where {
  const where = useContext(WhereContext);
  if (!where) throw new Error("A thing is drawn outside of a stop.");
  return where;
}
