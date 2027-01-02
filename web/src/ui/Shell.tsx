import type { ComponentChildren, ComponentType } from "preact";
import { BOARD, hrefTo, type Section } from "../route";
import { Unread } from "./bits";
import {
  AgentsIcon,
  BackIcon,
  BoardIcon,
  ChannelsIcon,
  SettingsIcon,
  WalkthroughsIcon,
} from "./icons";
import { useTitle } from "./title";

const SECTIONS: [Section, ComponentChildren, string, ComponentType][] = [
  ["board", "Board", hrefTo(BOARD), BoardIcon],
  ["channels", "Channels", hrefTo({ view: "channels", conversation: null }), ChannelsIcon],
  [
    "walkthroughs",
    // The one word that is too long for a narrow phone with large text. There it takes two lines.
    <>
      Walk
      <wbr />
      throughs
    </>,
    hrefTo({ view: "walkthroughs" }),
    WalkthroughsIcon,
  ],
  ["agents", "Agents", hrefTo({ view: "agents", agent: null }), AgentsIcon],
  ["settings", "Settings", hrefTo({ view: "settings" }), SettingsIcon],
];

/** The sections, down the side on a wide screen and along the bottom on a phone, around the open one. */
export function Shell({
  section,
  counts = {},
  notice,
  children,
}: {
  section: Section | null;
  /** How much there is in a section that the person should look at. */
  counts?: Partial<Record<Section, number>>;
  /** Something about the whole app that the person has to know. */
  notice?: string | null;
  children: ComponentChildren;
}) {
  return (
    <div class="shell">
      <nav class="sections" aria-label="Sections">
        {SECTIONS.map(([id, name, href, SectionIcon]) => (
          <a key={id} href={href} aria-current={id === section ? "page" : undefined}>
            <SectionIcon />
            <span>{name}</span>
            <Unread count={counts[id] ?? 0} what={id === "agents" ? "waiting for you" : "unread"} />
          </a>
        ))}
      </nav>
      <main class="view">
        {notice && (
          <p class="notice" role="status">
            {notice}
          </p>
        )}
        <div class="view-body">{children}</div>
      </main>
    </div>
  );
}

/** A list beside what is open in it. A phone shows one of the two: the list, until something is open. */
export function Split({
  name,
  list,
  children,
}: {
  name: string;
  list: ComponentChildren;
  /** What is open, or nothing. */
  children?: ComponentChildren;
}) {
  return (
    <div class={children ? "split open" : "split"}>
      <section class="split-list" aria-label={name}>
        {list}
      </section>
      <div class="split-detail">{children ?? <Empty title="Nothing is open" />}</div>
    </div>
  );
}

/** One page: a heading that stays in place, what scrolls under it, and a foot such as a composer. */
export function Page({
  title,
  lead,
  back,
  about,
  tools,
  titled = true,
  scrolls = true,
  foot,
  children,
}: {
  title: string;
  /** Where the back button of a phone goes. */
  back?: string;
  /** Stands before the title. */
  lead?: ComponentChildren;
  /** A few words on what it is, after the title. */
  about?: ComponentChildren;
  /** Buttons beside the title. */
  tools?: ComponentChildren;
  /** Off where it stands beside the page that the browser's tab is named after. */
  titled?: boolean | undefined;
  /** Off when something inside scrolls by itself. */
  scrolls?: boolean;
  foot?: ComponentChildren;
  children: ComponentChildren;
}) {
  useTitle(titled ? title : null);
  return (
    <section class="page" aria-label={title}>
      <header class="page-head">
        {back && (
          <a class="page-back" href={back} aria-label="Back">
            <BackIcon />
          </a>
        )}
        {lead}
        <h1>{title}</h1>
        {about}
        {tools && <div class="page-tools">{tools}</div>}
      </header>
      <div class={scrolls ? "page-body" : "page-body still"}>{children}</div>
      {foot && <footer class="page-foot">{foot}</footer>}
    </section>
  );
}

export function Empty({ title, children }: { title: string; children?: ComponentChildren }) {
  return (
    <div class="empty">
      <p class="empty-title">{title}</p>
      {children}
    </div>
  );
}
