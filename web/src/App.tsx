import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "preact/hooks";
import { arrive, queries, useFeed, useFeedStatus, useQuery, useSignIn } from "./data";
import { routeNow, takeAlong } from "./former";
import {
  BOARD,
  type BoardRoute,
  hrefTo,
  type KnownRoute,
  type Route,
  sectionOf,
  swap,
  useRoute,
} from "./route";
import { SignInPage } from "./SignIn";
import { Empty, Page, Shell } from "./ui/Shell";
import { AgentsView } from "./views/Agents";
import { BoardView } from "./views/Board";
import { ChannelsView } from "./views/Channels";
import { FileTicketView } from "./views/FileTicket";
import { OrInactive } from "./views/Inactive";
import { OutboxPage } from "./views/outbox/OutboxPanel";
import { SettingsView } from "./views/Settings";
import { TicketAlone } from "./views/Ticket";
import { WalkthroughsView } from "./views/Walkthroughs";
import { WalkthroughView } from "./views/walkthrough/WalkthroughView";
import { isStuck } from "./words";

export function App() {
  const signIn = useSignIn();
  if (signIn === "unknown") return <Knock />;
  if (signIn === "out") return <SignInPage />;
  return <Workspace />;
}

/** Shown until the server has said whether this browser is signed in. */
function Knock() {
  const [trouble, setTrouble] = useState<string | null>(null);
  const knock = useCallback(() => {
    arrive().catch((error: Error) => setTrouble(error.message));
  }, []);
  useEffect(() => {
    knock();
    const timer = setInterval(knock, 3000);
    return () => clearInterval(timer);
  }, [knock]);
  if (!trouble) return null;
  return (
    <main class="gate">
      <h1>Hopper is not there</h1>
      <p role="alert">{trouble}</p>
      <p>This page looks for it again by itself.</p>
    </main>
  );
}

function Workspace() {
  useFeed();
  const feed = useFeedStatus();
  const [route, now] = useRouteNow();
  const conversations = useQuery(queries.conversations()).data?.conversations ?? [];
  const channels = conversations.filter((one) => one.kind === "channel");
  const agents = useQuery(queries.agents({ worksite: null })).data?.agents ?? [];
  const walkthroughs = useQuery(queries.unreadWalkthroughs()).data;

  return (
    <Shell
      section={sectionOf(route)}
      counts={{
        channels: channels.reduce((sum, { unread }) => sum + unread, 0),
        walkthroughs: walkthroughs?.unread ?? 0,
        agents: agents.filter(isStuck).length,
      }}
      notice={feed === "lost" ? "Connection lost. What you see may be out of date." : null}
    >
      <OrInactive route={route}>
        <View route={route} now={now} />
      </OrInactive>
    </Shell>
  );
}

/** The page that is open, and how any page is called now: an address can name a folder that its worksite had. */
function useRouteNow(): [Route, (route: Route) => Route] {
  const asked = useRoute();
  const known = useQuery(queries.worksites()).data;
  // Before anything below is drawn, which reads what this browser remembers.
  useMemo(() => known && takeAlong(known), [known]);
  const now = useCallback((route: Route) => (known ? routeNow(known, route) : route), [known]);
  const route = useMemo(() => now(asked), [now, asked]);
  useLayoutEffect(() => {
    if (route !== asked) swap(hrefTo(route as KnownRoute));
  }, [route, asked]);
  return [route, now];
}

function View({ route, now }: { route: Route; now: (route: Route) => Route }) {
  // A ticket opens beside the board that was there before, whatever that showed.
  const board = useRef(BOARD);
  if (route.view === "board") board.current = route;

  switch (route.view) {
    case "board":
      return <BoardView board={route} open={null} />;
    case "channels":
      return (
        <ChannelsView
          conversation={route.conversation}
          ticket={route.ticket}
          agents={route.agents}
          outbox={route.outbox}
        />
      );
    case "file":
      return <FileTicketView worksite={route.worksite} />;
    case "ticket":
      if (route.alone) return <TicketAlone worksite={route.worksite} number={route.number} />;
      return (
        <BoardView
          board={now(board.current) as BoardRoute}
          open={{ worksite: route.worksite, number: route.number }}
        />
      );
    case "outbox":
      return <OutboxPage id={route.text} />;
    case "walkthroughs":
      return <WalkthroughsView />;
    case "walkthrough":
      return <WalkthroughView {...route} />;
    case "agents":
      return <AgentsView agent={route.agent} />;
    case "settings":
      return <SettingsView tab={route.tab ?? "agents"} />;
    case "unknown":
      return (
        <Page title="Not found">
          <Empty title="There is no page at this address">
            <a href={hrefTo(BOARD)}>Open the board</a>
          </Empty>
        </Page>
      );
  }
}
