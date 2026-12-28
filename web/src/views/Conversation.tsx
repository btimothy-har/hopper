import type { ComponentChildren, RefObject } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { api, cache, queries, useQuery } from "../data";
import { isEmpty, loadDraft } from "../drafts";
import { Markdown } from "../markdown";
import { type Line, lines, type Timeline, withNewest, withOlder } from "../timeline";
import { Attachments } from "../ui/Attachments";
import { Avatar, Time } from "../ui/bits";
import { Composer } from "../ui/Composer";
import { Failure, useSending } from "../ui/Dialog";
import { TicksIcon } from "../ui/icons";
import { Loaded } from "../ui/Loaded";
import type { PostsResponse, Receipt, WorksiteKey } from "../wire";
import { changeWords, clock, dayName, personName } from "../words";

/**
 * Whether an element is on the screen of a page that is being looked at. `null` until that is known, which is never
 * before `from`.
 */
function useSeen(target: RefObject<Element | null>, from: boolean): boolean | null {
  const [seen, setSeen] = useState<boolean | null>(null);
  useEffect(() => {
    if (!target.current || !from) return;
    let within = false;
    const update = () => setSeen(within && document.visibilityState === "visible");
    const observer = new IntersectionObserver((entries) => {
      within = entries.at(-1)?.isIntersecting ?? false;
      update();
    });
    observer.observe(target.current);
    document.addEventListener("visibilitychange", update);
    return () => {
      observer.disconnect();
      document.removeEventListener("visibilitychange", update);
    };
  }, [target, from]);
  return seen;
}

/** Everything said in one conversation, oldest first. What reaches the screen is marked as read. */
export function Posts({ id, ...how }: { id: number } & Partial<Shown>) {
  const answer = useQuery(queries.posts(id));
  return <Loaded answer={answer}>{(page) => <PostList key={id} page={page} {...how} />}</Loaded>;
}

interface Shown {
  /** Something lies on top of all of it. */
  covered: boolean;
  /** What stands above the posts is there, so that they have their room. */
  ready: boolean;
  /** The post to go to and to mark, which may be older than those on the page. */
  wanted: { post: number } | null;
}

function PostList({
  page,
  covered = false,
  ready = true,
  wanted = null,
}: { page: PostsResponse } & Partial<Shown>) {
  const { conversation } = page;
  const [held, setHeld] = useState<Timeline>(() => withNewest(null, page));
  // Where the person had read to when this was opened. The line stays there while they read on.
  // A ticket has none: what agents tell each other there is not news for the person.
  const [readThrough] = useState(
    conversation.kind === "channel" ? conversation.read_through : Number.POSITIVE_INFINITY,
  );
  const end = useRef<HTMLDivElement>(null);
  const [filled, setFilled] = useState(false);
  const opened = filled && ready;
  // While older posts are fetched the end is on the screen, and nobody has read what comes before it.
  const atEnd = useSeen(end, opened);
  const marked = useRef(0);

  useLayoutEffect(() => setHeld((before) => withNewest(before, page)), [page]);

  // A channel opens where the person stopped reading, which may be further back than the newest page.
  const list = useRef<HTMLOListElement>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: once, when it is opened
  useEffect(() => {
    const start = async () => {
      let now = held;
      while (conversation.unread > 0 && now.older) {
        const before = now.posts[0]?.id ?? 0;
        if (before <= readThrough) break;
        const more = await api.olderPosts(conversation.id, before);
        now = withOlder(now, before, more);
        setHeld((latest) => withOlder(latest, before, more));
      }
    };
    // Without the older ones it opens at the first of those that are here.
    start()
      .catch(() => {})
      .finally(() => setFilled(true));
  }, []);
  useLayoutEffect(() => {
    if (opened) list.current?.querySelector(".divider.new")?.scrollIntoView({ block: "start" });
  }, [opened]);

  const newest = held.posts.at(-1)?.id ?? 0;
  const { id, unread } = conversation;
  useEffect(() => {
    // Being at the end is not having seen it: something may lie on top of all of it.
    if (!atEnd || covered || unread === 0 || marked.current >= newest) return;
    marked.current = newest;
    api.markRead(id, newest).catch(() => {
      // Nothing is lost: it stays unread, and the next post or visit tries again.
      marked.current = 0;
    });
  }, [atEnd, covered, unread, newest, id]);

  const older = useSending(async () => {
    const before = held.posts[0]?.id;
    if (!before) return;
    const more = await api.olderPosts(id, before);
    setHeld((now) => withOlder(now, before, more));
  });

  // Page by page back to the post that is wanted. A page that could not be read ends it, and the reason stands on top.
  const asked = useRef<Shown["wanted"]>(null);
  const reached = useRef<Shown["wanted"]>(null);
  const top = useRef<HTMLDivElement>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `older` is new on each draw
  useEffect(() => {
    if (!wanted || !opened || reached.current === wanted || older.sending) return;
    if (older.failure && asked.current === wanted) {
      reached.current = wanted;
      top.current?.scrollIntoView({ block: "start" });
      return;
    }
    if (held.older && (held.posts[0]?.id ?? 0) > wanted.post) {
      asked.current = wanted;
      void older.send();
      return;
    }
    reached.current = wanted;
    list.current?.querySelector("[aria-current]")?.scrollIntoView({ block: "center" });
  }, [wanted, opened, held, older.sending]);

  return (
    <div class="posts">
      {held.older && (
        <div ref={top} class="older">
          <button
            type="button"
            class="button"
            disabled={older.sending}
            onClick={() => void older.send()}
          >
            Show older posts
          </button>
          <Failure message={older.failure} />
        </div>
      )}
      {held.posts.length === 0 && <p class="quiet">Nobody has said anything here yet.</p>}
      <ol ref={list} class="post-list" aria-label="Posts">
        {lines(held.posts, readThrough).map((line) => (
          <PostLine
            key={line.post.id}
            line={line}
            worksite={conversation.worksite}
            marked={line.post.id === wanted?.post}
          />
        ))}
      </ol>
      {conversation.kind === "channel" && atEnd === false && held.posts.length > 0 && (
        <div class="to-newest">
          <button type="button" class="button" onClick={() => end.current?.scrollIntoView()}>
            {unread > 0 ? `${unread} unread` : "Newest"} <span aria-hidden="true">↓</span>
          </button>
        </div>
      )}
      <div ref={end} class="posts-end" />
    </div>
  );
}

function PostLine({
  line,
  worksite,
  marked,
}: {
  line: Line;
  worksite: WorksiteKey;
  marked: boolean;
}) {
  const { post, startsDay, startsNew, joins } = line;
  const name = personName(post.author);
  const time = <Time at={post.at}>{clock(post.at)}</Time>;
  const looks = joins ? "post joins" : "post";
  return (
    <li aria-current={marked || undefined}>
      {startsDay && (
        <p class="divider">
          <span>{dayName(post.at, Date.now())}</span>
        </p>
      )}
      {startsNew && <p class="divider new">New</p>}
      <div class={looks}>
        <div class="post-side">
          {joins ? time : <Avatar person={post.author} small={post.change !== null} />}
        </div>
        <div>
          {post.change ? (
            <p class="change">
              <strong>{name}</strong> {changeWords[post.change]} {time}
            </p>
          ) : (
            <p class={joins ? "post-head hidden" : "post-head"}>
              <strong>{name}</strong> {!joins && time}
            </p>
          )}
          {post.text && <Markdown text={post.text} worksite={worksite} />}
          <Attachments files={post.attachments} />
        </div>
        {post.author.kind === "human" && !post.change && <Ticks receipts={post.receipts} />}
      </div>
    </li>
  );
}

/** One tick once it is sent, and two once every agent it is for has seen it. */
function Ticks({ receipts }: { receipts: Receipt[] }) {
  const seen = receipts.filter((one) => one.progress !== "posted");
  const all = seen.length > 0 && seen.length === receipts.length;
  const words =
    seen.length === 0
      ? "Sent"
      : `Seen by ${seen.map((one) => `${personName(one.agent)} at ${clock(one.at)}`).join(", ")}`;
  return (
    <span class={all ? "ticks seen" : "ticks"} role="img" aria-label={words} title={words}>
      <TicksIcon double={all} />
    </span>
  );
}

const draftOf = (conversation: number) => `conversation:${conversation}`;

/** A line under a ticket's posts, for a word from the person. It opens into the composer, and closes once that is empty. */
export function Comment({ id }: { id: number }) {
  const written = () => !isEmpty(loadDraft(draftOf(id)));
  const [open, setOpen] = useState(written);
  const [pressed, setPressed] = useState(false);
  if (!open) {
    return (
      <button
        type="button"
        class="link comment"
        onClick={() => {
          setPressed(true);
          setOpen(true);
        }}
      >
        Add a comment
      </button>
    );
  }
  return (
    <div
      class="comment"
      onFocusOut={({ currentTarget, relatedTarget }) => {
        const within = relatedTarget instanceof Node && currentTarget.contains(relatedTarget);
        // Choosing a file takes the focus from the whole page, and one may still be on its way.
        const chooses = !document.hasFocus() || currentTarget.querySelector("[aria-busy=true]");
        if (!within && !chooses && !written()) setOpen(false);
      }}
    >
      <PostComposer
        id={id}
        label="Add a comment"
        focused={pressed}
        onPosted={() => setOpen(false)}
      />
    </div>
  );
}

/** Where a post is written. `onPosted` runs once it is stored. */
export function PostComposer({
  id,
  label,
  focused,
  onPosted,
}: {
  id: number;
  label: string;
  focused?: boolean;
  onPosted?: () => void;
}) {
  return (
    <Composer
      draft={draftOf(id)}
      label={label}
      focused={focused}
      onSend={async (text, key, attachments) => {
        await api.writePost(id, { text, key, attachments });
        // The feed says so too, but it may be down.
        cache.again(queries.posts(id).path);
        onPosted?.();
      }}
    />
  );
}

/** A scroller that opens at its end and stays there while more is added. */
export function FromTheEnd({ children }: { children: ComponentChildren }) {
  return (
    <div class="from-the-end">
      <div>{children}</div>
    </div>
  );
}
