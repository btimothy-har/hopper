import type { ComponentChildren } from "preact";
import { useState } from "preact/hooks";
import { agentMoved, api, isUnreachable, mayBeLost, queries, useQuery } from "../data";
import { hrefTo } from "../route";
import { AgentBadge, Fact, StateBadge, TicketLink, Time } from "../ui/bits";
import { ActionButton, Failure, FormDialog } from "../ui/Dialog";
import { Loaded } from "../ui/Loaded";
import { Page } from "../ui/Shell";
import type { Agent, AgentId } from "../wire";
import {
  type AgentOffer,
  agentLine,
  agentOffers,
  type CheckRun,
  fullTime,
  outdatedLine,
  personName,
  terminalCommand,
} from "../words";
import { Checks } from "./Checks";
import { Scratchpad } from "./Scratchpad";
import { Terminal } from "./Terminal";
import { CheckRecord, Transcript } from "./Transcript";
import { FolderGone } from "./WorksitePlace";
import { WorksiteMark } from "./worksites";

const LIST = hrefTo({ view: "agents", agent: null });

export function SessionPage({
  id,
  back = LIST,
  titled,
  tools,
}: {
  id: AgentId;
  back?: string;
  /** Off where it stands beside another page. */
  titled?: boolean;
  /** More buttons beside the tabs. */
  tools?: ComponentChildren;
}) {
  const answer = useQuery(queries.agent(id));
  const agent = answer.data;
  const name = agent ? personName(agent.person) : "Agent";
  const [tab, setTab] = useState<Tab>("Session");
  // It stands in the place of the session until the person goes back or takes a tab.
  const [record, setRecord] = useState<{ blueprint: number; run: CheckRun } | null>(null);
  // Only a Foreman keeps notes.
  const tabs: Tab[] =
    agent?.person.kind === "foreman" ? ["Session", "Terminal", "Notes"] : ["Session", "Terminal"];

  return (
    <Page
      title={name}
      lead={agent && <WorksiteMark worksite={agent.worksite} />}
      back={back}
      titled={titled}
      scrolls={false}
      tools={
        <>
          <div class="tabs">
            {tabs.map((one) => (
              <button
                key={one}
                type="button"
                aria-pressed={one === tab && !record}
                onClick={() => {
                  setRecord(null);
                  setTab(one);
                }}
              >
                {one}
              </button>
            ))}
          </div>
          {tools}
        </>
      }
    >
      <div class="session">
        <Loaded answer={answer}>
          {(held) => (
            <About
              key={id}
              id={id}
              agent={held}
              onRecord={(blueprint, run) => setRecord({ blueprint, run })}
            />
          )}
        </Loaded>
        {agent && record && (
          <CheckRecord
            key={`${record.blueprint} ${record.run.step} ${record.run.run}`}
            {...record}
            worksite={agent.worksite}
            onClose={() => setRecord(null)}
          />
        )}
        {agent && !record && tab === "Session" && <Transcript id={id} agent={agent} />}
        {agent && !record && tab === "Terminal" && <Terminal id={id} />}
        {agent && !record && tab === "Notes" && <Scratchpad id={id} worksite={agent.worksite} />}
      </div>
    </Page>
  );
}

type Tab = "Session" | "Terminal" | "Notes";

function About({
  id,
  agent,
  onRecord,
}: {
  id: AgentId;
  agent: Agent;
  onRecord: (blueprint: number, run: CheckRun) => void;
}) {
  const [asking, setAsking] = useState<"restart" | "close" | null>(null);
  // What the server said of a Stop. The agent can be stopped although something of it may still run.
  const [refused, setRefused] = useState<string | null>(null);
  const line = agentLine(agent);
  const outdated = outdatedLine(agent);
  const stop = async () => {
    setRefused(null);
    try {
      await api.stopAgent(id);
    } catch (error) {
      if (error instanceof Error && !isUnreachable(error)) setRefused(error.message);
      throw error;
    } finally {
      agentMoved(agent.worksite, id);
    }
  };

  return (
    <section class="session-about" aria-label="About this agent">
      <p class="ticket-state">
        <AgentBadge agent={agent} />
        {agent.since !== null && (
          <span class="quiet">
            since <Time at={agent.since}>{fullTime(agent.since)}</Time>
          </span>
        )}
      </p>
      {line && <p class="session-line">{line}</p>}
      {agent.person.kind === "foreman" && <FolderGone worksite={agent.worksite} />}
      {agent.state === "stopped" && (
        <>
          <p class="session-line quiet">
            A program that it set loose from itself, such as with nohup, can still run.
          </p>
          <Failure message={refused} />
        </>
      )}
      {agent.person.kind === "operator" && <Checks key={id} id={id} onOpen={onRecord} />}
      {agent.state !== "closed" && (
        <p class="session-line">
          <span class="quiet">Talk to it in a terminal:</span> <code>{terminalCommand(agent)}</code>
        </p>
      )}
      {outdated && <p class="session-line quiet">{outdated}</p>}
      <div class="buttons">
        {agentOffers(agent).map((offer) =>
          offer === "stop" ? (
            // Another state is another button: what went wrong with a stop does not outlast the state.
            <ActionButton key={`stop ${agent.state} ${agent.since}`} name="Stop" action={stop} />
          ) : (
            <button key={offer} type="button" class="button" onClick={() => setAsking(offer)}>
              {OFFER_NAMES[offer]}
            </button>
          ),
        )}
      </div>
      {(agent.holds.length > 0 || agent.copy) && (
        <details class="ticket-more">
          <summary>Tickets and working copy</summary>
          <dl>
            {agent.holds.length > 0 && (
              <Fact name="Holds">
                {agent.holds.map((ticket) => (
                  <p key={ticket.number}>
                    <TicketLink worksite={agent.worksite} ticket={ticket} />{" "}
                    <StateBadge state={ticket.state} />
                  </p>
                ))}
              </Fact>
            )}
            {agent.copy && (
              <>
                <Fact name="Branch">
                  <code>{agent.copy.branch}</code>
                </Fact>
                <Fact name="Working copy">
                  <code>{agent.copy.path}</code>
                </Fact>
              </>
            )}
          </dl>
        </details>
      )}
      {asking && (
        <SureDialog id={id} agent={agent} offer={asking} onClose={() => setAsking(null)} />
      )}
    </section>
  );
}

const OFFER_NAMES: Record<Exclude<AgentOffer, "stop">, string> = {
  restart: "Restart",
  close: "Close",
};

function SureDialog({
  id,
  agent,
  offer,
  onClose,
}: {
  id: AgentId;
  agent: Agent;
  offer: "restart" | "close";
  onClose: () => void;
}) {
  const job = agent.person.kind === "operator";
  return (
    <FormDialog
      title={`${OFFER_NAMES[offer]} ${personName(agent.person)}`}
      submit={OFFER_NAMES[offer]}
      onClose={onClose}
      onSubmit={async () => {
        try {
          await mayBeLost(
            offer === "restart" ? api.restartAgent(id) : api.closeAgent(id),
            "Look at its state",
          );
        } finally {
          agentMoved(agent.worksite, id);
        }
      }}
    >
      {offer === "restart" && (
        <p>
          It goes on with the same conversation in a new session. A turn that runs now is cut off.
        </p>
      )}
      {offer === "close" && job && (
        <p>
          Its session ends, its tickets go back to the queue and its working copy is removed. Work
          that was not committed is saved as a patch first, and the branch stays. This can take a
          while.
        </p>
      )}
      {offer === "close" && !job && (
        <p>
          Nobody hands out tickets here until another comes online, which your next message in a
          channel sees to. Its jobs have to be closed first.
        </p>
      )}
    </FormDialog>
  );
}
