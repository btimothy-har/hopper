import { useState } from "preact/hooks";
import { queries, useQuery } from "../data";
import { hrefTo } from "../route";
import { AgentBadge } from "../ui/bits";
import { Toggle } from "../ui/Dialog";
import { Split } from "../ui/Shell";
import { useTitle } from "../ui/title";
import type { Agent, AgentId, Worksite } from "../wire";
import { agentId, outdatedLine, personName } from "../words";
import { SessionPage } from "./Session";
import { AddWorksite, ByWorksite, WorksiteMark } from "./worksites";

export function AgentsView({ agent }: { agent: AgentId | null }) {
  useTitle(agent ? null : "Agents");
  return (
    <Split name="Agents" list={<Fleet open={agent} />}>
      {agent && <SessionPage key={agent} id={agent} />}
    </Split>
  );
}

function Fleet({ open }: { open: AgentId | null }) {
  const [closed, setClosed] = useState(false);
  const agents = useQuery(queries.agents({ worksite: null, closed }));

  return (
    <div class="sidebar">
      <h1 class="sidebar-title">Agents</h1>
      <ByWorksite answer={agents}>
        {(worksite, all) => (
          <WorksiteAgents
            key={worksite.key}
            worksite={worksite}
            open={open}
            agents={all.agents.filter((one) => one.worksite === worksite.key)}
          />
        )}
      </ByWorksite>
      <div class="sidebar-foot">
        <AddWorksite look="link" />
        <Toggle on={closed} onChange={setClosed}>
          Show closed agents
        </Toggle>
      </div>
    </div>
  );
}

export function WorksiteAgents({
  worksite,
  agents,
  open,
  hrefOf = (agent) => hrefTo({ view: "agents", agent }),
}: {
  worksite: Worksite;
  agents: Agent[];
  open: AgentId | null;
  /** Where a row leads. */
  hrefOf?: (agent: AgentId) => string;
}) {
  return (
    <section class="worksite-group" aria-label={worksite.label}>
      <header>
        <h2>
          <WorksiteMark worksite={worksite.key} size="large" />
        </h2>
      </header>
      <ul>
        {agents.map((one) => {
          const id = agentId(one.person);
          if (!id) return null;
          const outdated = outdatedLine(one);
          return (
            <li key={id}>
              <a href={hrefOf(id)} class="row" aria-current={id === open ? "page" : undefined}>
                <span class="row-name">
                  {personName(one.person)}
                  {one.holds.length > 0 && (
                    <span class="quiet">
                      {" "}
                      {one.holds.map((ticket) => `#${ticket.number}`).join(", ")}
                    </span>
                  )}
                  {one.level && <span class="quiet"> {one.level}</span>}
                  {one.checking !== null && (
                    <span class="row-more quiet">Step {one.checking} is being checked</span>
                  )}
                  {outdated && <span class="row-more row-whole quiet">{outdated}</span>}
                </span>
                <AgentBadge agent={one} />
              </a>
            </li>
          );
        })}
      </ul>
      {agents.length === 0 && <p class="quiet">No agent is here.</p>}
    </section>
  );
}
