import { createContext } from "preact";
import { useContext } from "preact/hooks";
import type { Where } from "../../walkthrough/comments";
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

/** Whether any file changed. Without a change there is nothing that a file could have stayed out of. */
export const HasDiffContext = createContext(false);

/** Where the thing stands that is being drawn. */
export const WhereContext = createContext<Where | null>(null);

export function useWhere(): Where {
  const where = useContext(WhereContext);
  if (!where) throw new Error("A thing is drawn outside of a stop.");
  return where;
}
