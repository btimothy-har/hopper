import type { StopAt } from "../../src/route";
import type { StandIn } from "./stand-in";
import type { MadeWalkthrough } from "./walkthroughs";
import { OPERATOR } from "./workspace";

export const REPO = "/work/repo";

/** Makes a walkthrough for a ticket of that name, and says where its stops are. */
export function make(
  { workspace }: StandIn,
  made: MadeWalkthrough,
  title = "Show it",
): (stop: StopAt) => string {
  if (workspace.worksites.length === 0) workspace.addWorksite(REPO);
  const body = "So that it is seen.";
  const ticket = workspace.file({ worksite: REPO, title, body, key: title });
  const number = workspace.walkthroughs.add(REPO, ticket.number, OPERATOR, made);
  return (stop) => `/#/walkthroughs/${number}/${stop}?worksite=${encodeURIComponent(REPO)}`;
}
