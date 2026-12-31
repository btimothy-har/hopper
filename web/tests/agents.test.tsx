import { renderToString } from "preact-render-to-string";
import { expect, test } from "vitest";
import { WorksiteAgents } from "../src/views/Agents";
import type { Agent, AgentState, Person, Worksite } from "../src/wire";
import { isStuck, outdatedLine } from "../src/words";

const OPERATOR: Person = {
  kind: "operator",
  agent_id: "ag_1",
  floor_id: "fl_1",
  job: { id: "jb_1", name: "kestrel" },
};
const WORKSITE: Worksite = { key: "/work/repo", label: "repo" } as Worksite;
const SAID = "Started before the last upgrade. Restart it to get the new version.";

const agent = (outdated: boolean, state: AgentState = { state: "idle" }): Agent => ({
  person: OPERATOR,
  worksite: WORKSITE.key,
  conversation_id: 1,
  since: null,
  holds: [],
  copy: null,
  level: null,
  checking: null,
  outdated,
  ...state,
});

const list = (one: Agent) =>
  renderToString(<WorksiteAgents worksite={WORKSITE} agents={[one]} open={null} />);

test("an agent from before an upgrade says so in the list, quietly", () => {
  expect(list(agent(true))).toContain(`<span class="row-more row-whole quiet">${SAID}</span>`);
  expect(list(agent(false))).not.toContain(SAID);
  expect(outdatedLine(agent(false))).toBeNull();
});

test("it is no fault: it looks as it did and counts for nobody who waits", () => {
  const badge = '<span class="state agent-idle">Idle</span>';
  expect(list(agent(true))).toContain(badge);
  expect(list(agent(false))).toContain(badge);
  expect(isStuck(agent(true))).toBe(false);
});
