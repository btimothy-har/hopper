import type { ComponentChildren } from "preact";
import { useState } from "preact/hooks";
import { api, queries, useQuery, worksitesMoved } from "../data";
import { BOARD, hrefTo, type Route } from "../route";
import { ActionButton, FormDialog } from "../ui/Dialog";
import { Loaded } from "../ui/Loaded";
import { Empty, Page } from "../ui/Shell";
import type { ActOnWorksite, Agent, Worksite } from "../wire";
import { personName } from "../words";
import { ChangePlace } from "./WorksitePlace";

const SETTINGS = hrefTo({ view: "settings", tab: "worksites" });

type Named = Pick<Worksite, "key" | "label">;

/** Those whose program runs, or is about to. */
export const running = (agents: Agent[]) =>
  agents.filter(({ state }) => !["stopped", "ended", "closed"].includes(state));

/** Those agents as part of a sentence, the Foreman first: "the Foreman, kestrel and merlin". */
export function named(agents: Pick<Agent, "person">[]): string {
  const foremanFirst = [...agents].sort(
    (a, b) => Number(b.person.kind === "foreman") - Number(a.person.kind === "foreman"),
  );
  const names = foremanFirst.map(({ person }) =>
    person.kind === "foreman" ? "the Foreman" : personName(person),
  );
  const last = names.pop() ?? "";
  return names.length > 0 ? `${names.join(", ")} and ${last}` : last;
}

async function act(body: ActOnWorksite): Promise<void> {
  try {
    await api.actOnWorksite(body);
  } finally {
    // Also after a failure: the worksite may be inactive with something still to stop.
    worksitesMoved();
  }
}

/** The button on a worksite, with the dialog that says what it stops. */
export function MakeInactive({ worksite: { key, label } }: { worksite: Named }) {
  const [asking, setAsking] = useState(false);
  return (
    <>
      <button
        type="button"
        class="button small"
        aria-label={`Make inactive: ${label}`}
        onClick={() => setAsking(true)}
      >
        Make inactive
      </button>
      {asking && <Dialog worksite={{ key, label }} onClose={() => setAsking(false)} />}
    </>
  );
}

function Dialog({ worksite: { key, label }, onClose }: { worksite: Named; onClose: () => void }) {
  const agents = useQuery(queries.agents({ worksite: key }));
  return (
    <FormDialog
      title={`Make ${label} inactive`}
      submit="Make inactive"
      onClose={onClose}
      onSubmit={async () => {
        if (!agents.data) throw new Error("Still finding out what runs. Try again in a moment.");
        await act({ worksite: key, action: "make_inactive" });
      }}
    >
      <Loaded answer={agents}>
        {({ agents }) => {
          const stops = running(agents);
          return stops.length > 0 ? (
            <p>
              <strong>This stops {named(stops)}.</strong> What they are in the middle of is cut off.
              A check that runs goes on to its end.
            </p>
          ) : (
            <p>Nothing runs in it now.</p>
          );
        }}
      </Loaded>
      <p>
        It leaves the side bar, the board, the agents and every list, and nothing runs in it until
        you make it active again. Its tickets, conversations and working copies are kept.
      </p>
    </FormDialog>
  );
}

/** The inactive worksites, at the end of the settings of worksites. */
export function InactiveWorksites({ worksites }: { worksites: Worksite[] }) {
  if (worksites.length === 0) return null;
  return (
    <>
      <h3>Inactive</h3>
      <p class="quiet">
        Nothing runs in these. Once one is active again, its agents stay stopped until you press
        Restart.
      </p>
      {worksites.map((one) => (
        <section key={one.key} class="settings-worksite" aria-label={one.label}>
          <h3>{one.label}</h3>
          {one.label !== one.key && <p class="quiet">{one.key}</p>}
          <StillRunning worksite={one} />
          <div class="buttons">
            <ActionButton
              name="Make active"
              label={`Make active: ${one.label}`}
              look="button small"
              action={() => act({ worksite: one.key, action: "make_active" })}
            />
            <ChangePlace worksite={one} />
          </div>
        </section>
      ))}
    </>
  );
}

function StillRunning({ worksite }: { worksite: Worksite }) {
  const agents = useQuery(queries.agents({ worksite: worksite.key })).data?.agents ?? [];
  const left = running(agents);
  if (left.length === 0) return null;
  return <p role="status">Still being stopped: {named(left)}.</p>;
}

/** What an address leads to, or for one that leads into an inactive worksite, what that is. */
export function OrInactive({ route, children }: { route: Route; children: ComponentChildren }) {
  const inactive = useQuery(queries.worksites()).data?.inactive ?? [];
  const some = inactive.length > 0;
  const conversation = some && route.view === "channels" ? route.conversation : null;
  const agent = some && route.view === "agents" ? route.agent : null;
  const posts = useQuery(conversation ? queries.posts(conversation) : null);
  const session = useQuery(agent ? queries.agent(agent) : null);

  let key = posts.data?.conversation.worksite ?? session.data?.worksite;
  if ("worksite" in route) key = route.worksite ?? undefined;
  if (route.view === "channels" && route.ticket) key ??= route.ticket.worksite;
  const found = inactive.find((one) => one.key === key);
  if (!found) return <>{children}</>;

  return (
    <Page title={found.label} back={hrefTo(BOARD)}>
      <Empty title="This worksite is inactive">
        <p>
          {found.key}: nothing runs in it. Its tickets, conversations and agents are kept. Make it
          active in <a href={SETTINGS}>Settings, under Worksites</a>.
        </p>
      </Empty>
    </Page>
  );
}
