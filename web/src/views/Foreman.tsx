import { agentMoved, api, mayBeLost, queries, useQuery } from "../data";
import { hrefTo } from "../route";
import { ActionButton } from "../ui/Dialog";
import type { Agent, AgentId, WorksiteKey } from "../wire";
import { agentId, agentStates, leadsFloor } from "../words";

/** The Foreman of a worksite. `undefined` until it is known, and `null` when there is none. */
export function useForeman(worksite: WorksiteKey): Agent | null | undefined {
  const agents = useQuery(queries.agents({ worksite })).data?.agents;
  return agents && (agents.find(leadsFloor) ?? null);
}

/** Whether nobody is there to read what is written, and a message starts one. Not so after the person stopped it. */
export const isOffline = (foreman: Agent | null | undefined) =>
  foreman === null || foreman?.state === "ended";

/** What stands above the message field once the person stopped the Foreman. A message starts nobody then. */
export function StoppedForeman({ foreman }: { foreman: Agent }) {
  const id = agentId(foreman.person);
  return (
    <div class="foreman-stopped">
      <p>You stopped the Foreman. It reads your messages once you restart it.</p>
      <ActionButton
        name="Restart"
        look="button small"
        action={async () => {
          if (!id) return;
          try {
            await mayBeLost(api.restartAgent(id), "Look at its state");
          } finally {
            agentMoved(foreman.worksite, id);
          }
        }}
      />
    </div>
  );
}

/** Starts the Foreman of a worksite, or the one it had, which goes on where it was. It then reads what waits for it. */
export async function bringOnline(worksite: WorksiteKey, foreman: Agent | null): Promise<void> {
  const had = foreman && agentId(foreman.person);
  const { person } = had ? await api.restartAgent(had) : await api.startForeman({ worksite });
  const id = agentId(person);
  if (id) agentMoved(worksite, id);
}

/** What the Foreman is doing, as a dot and a word, with the way to its page once it has one. */
export function Presence({
  foreman,
  hrefOf = (agent) => hrefTo({ view: "agents", agent }),
}: {
  foreman: Agent | null;
  /** Where the way to its session leads. */
  hrefOf?: ((agent: AgentId) => string) | undefined;
}) {
  const id = foreman && agentId(foreman.person);
  const offline = isOffline(foreman);
  const word = foreman && !offline ? agentStates[foreman.state] : "Offline";
  const said = (
    <>
      <span
        class={offline ? "presence-dot" : `presence-dot agent-${foreman?.state}`}
        aria-hidden="true"
      />
      <span class="hidden">Foreman · </span>
      <span class="presence-word">{word}</span>
    </>
  );
  if (!id) return <span class="presence">{said}</span>;
  return (
    <a class="presence" href={hrefOf(id)}>
      {said}
    </a>
  );
}
