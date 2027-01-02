import type { WalkthroughAt } from "../../src/route";
import type { StandIn } from "./stand-in";
import type { MadeWalkthrough } from "./walkthroughs";
import { OPERATOR } from "./workspace";

export const REPO = "/work/repo";

/** Makes a walkthrough for a ticket of that name, and says where its stops are. */
export function make(
  { workspace }: StandIn,
  made: MadeWalkthrough,
  title = "Show it",
  worksite = REPO,
): (stop: WalkthroughAt) => string {
  if (!workspace.worksites.some(({ key }) => key === worksite)) workspace.addWorksite(worksite);
  const body = "So that it is seen.";
  const ticket = workspace.file({ worksite, title, body, key: title });
  const number = workspace.walkthroughs.add(worksite, ticket.number, OPERATOR, made);
  return (stop) => `/#/walkthroughs/${number}/${stop}?worksite=${encodeURIComponent(worksite)}`;
}
