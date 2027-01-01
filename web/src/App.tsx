import { useCallback, useEffect, useRef, useState } from "preact/hooks";
import { arrive, queries, useFeed, useFeedStatus, useQuery, useSignIn } from "./data";
import { BOARD, hrefTo, type Route, sectionOf, useRoute } from "./route";
import { SignInPage } from "./SignIn";
import { Empty, Page, Shell } from "./ui/Shell";
import { AgentsView } from "./views/Agents";
import { BoardView } from "./views/Board";
import { ChannelsView } from "./views/Channels";
import { FileTicketView } from "./views/FileTicket";
import { OrInactive } from "./views/Inactive";
import { SettingsView } from "./views/Settings";
import { TicketAlone } from "./views/Ticket";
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
  const route = useRoute();
  const conversations = useQuery(queries.conversations()).data?.conversations ?? [];
  const channels = conversations.filter((one) => one.kind === "channel");
  const agents = useQuery(queries.agents({ worksite: null })).data?.agents ?? [];

  return (
    <Shell
      section={sectionOf(route)}
      counts={{
        channels: channels.reduce((sum, { unread }) => sum + unread, 0),
        agents: agents.filter(isStuck).length,
      }}
      notice={feed === "lost" ? "Connection lost. What you see may be out of date." : null}
    >
      <OrInactive route={route}>
        <View route={route} />
      </OrInactive>
    </Shell>
  );
}

function View({ route }: { route: Route }) {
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
        />
      );
    case "file":
      return <FileTicketView worksite={route.worksite} />;
    case "ticket":
      if (route.alone) return <TicketAlone worksite={route.worksite} number={route.number} />;
      return (
        <BoardView
          board={board.current}
          open={{ worksite: route.worksite, number: route.number }}
        />
      );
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
