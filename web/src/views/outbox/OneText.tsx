import type { ComponentChildren } from "preact";
import { useRef } from "preact/hooks";
import { comparedWith, othersChanged } from "../../changes";
import { queries, useQuery } from "../../data";
import { Markdown } from "../../markdown";
import { isOpen } from "../../outbox";
import type { OpenText } from "../../route";
import { Loaded } from "../../ui/Loaded";
import { Page } from "../../ui/Shell";
import type { OutboxDetail, TextVersion } from "../../wire";
import { CommentCard } from "../walkthrough/Comments";
import { CommentingContext } from "../walkthrough/commenting";
import { useCommentingOnText } from "./commenting";
import { useEditing } from "./editing";
import { EditFoot, Foot } from "./Foot";
import { keyOf, useArrival, useKept, useReading } from "./kept";
import { Changes, EditedPaper, Paper } from "./Paper";
import { usePause } from "./pause";

/** One text: where it goes, how its readers will see it, and what the person says to it. */
export function OneText({
  worksite,
  number,
  back,
  tools,
  titled = false,
}: OpenText & {
  back: string;
  tools?: ComponentChildren;
  /** Whether the browser's tab has its name. */
  titled?: boolean;
}) {
  const answer = useQuery(queries.outboxText(worksite, number));
  const name = keyOf({ worksite, number });
  const [version, read] = useReading(name, answer.data?.versions ?? []);
  const page = { title: version?.content.title ?? `O${number}`, titled, back, tools };
  if (!answer.data || !version) {
    return (
      <Page {...page}>
        <Loaded answer={answer}>{() => null}</Loaded>
      </Page>
    );
  }
  return (
    <Judged
      detail={answer.data}
      version={version}
      onRead={read}
      page={page}
      trouble={<Loaded answer={answer}>{() => null}</Loaded>}
    />
  );
}

/** All that the person needs to judge it. */
function Judged({
  detail,
  version,
  onRead,
  page,
  trouble,
}: {
  detail: OutboxDetail;
  /** The one that is read. A newer one may be there. */
  version: TextVersion;
  onRead: (version: number) => void;
  page: { title: string; titled: boolean; back: string; tools?: ComponentChildren };
  /** Why it could not be read again. */
  trouble: ComponentChildren;
}) {
  const { text } = detail;
  const { worksite } = text;
  const { to, context, evidence, command } = version.content;
  const open = isOpen(text.standing.stage);
  const commenting = useCommentingOnText(detail);
  const editing = useEditing(detail, version, onRead);
  const name = keyOf(text);
  const [compares, setCompares] = useKept(`${name} compares ${version.number}`, true);
  // What was sent is shown as it was sent.
  const until = detail.versions.filter((one) => one.number <= version.number);
  const before = open ? comparedWith(until, detail.comments) : undefined;
  const root = useRef<HTMLDivElement>(null);
  useArrival(name, root);
  const isPaused = usePause(text, `${version.number} ${editing.words !== null}`);
  // What waits on another version than this one goes along when it is sent back, so it is in sight.
  const others = commenting.comments.filter(
    ({ place, sent_at }) =>
      sent_at === null && "version" in place && place.version !== version.number,
  );
  return (
    <CommentingContext.Provider value={commenting}>
      <Page
        {...page}
        // A comment that is being written has its own buttons, and a phone has no room for both.
        foot={
          editing.words ? (
            <EditFoot editing={editing} newest={text.standing.version} isPaused={isPaused} />
          ) : (
            !commenting.writing && (
              <Foot
                text={text}
                version={version.number}
                editing={editing}
                isPaused={isPaused}
                onRead={onRead}
              />
            )
          )
        }
      >
        {trouble}
        <div class="out" ref={root}>
          <p class="out-to">To {to}</p>
          <div class="out-context">
            <Markdown text={context} worksite={worksite} hasAddresses />
          </div>
          {others.length > 0 && (
            <section class="out-earlier" aria-label="Not sent, on another version">
              {others.map((comment) => (
                <CommentCard key={comment.number} comment={comment} where={comment.label} />
              ))}
            </section>
          )}
          {editing.words ? (
            <EditedPaper editing={editing} />
          ) : (
            <>
              {before && (
                <Again
                  key={version.number}
                  before={before}
                  version={version}
                  compares={compares}
                  onCompare={setCompares}
                />
              )}
              <Paper version={version} before={compares ? before : undefined} open={open} />
              {open && <p class="out-hint">Press a part of it to comment.</p>}
            </>
          )}
          {evidence && (
            <Folded name={`${name} evidence`} title="Supporting evidence">
              <Markdown text={evidence} worksite={worksite} hasAddresses />
            </Folded>
          )}
          <Folded name={`${name} command`} title="The command that sends it">
            <pre>
              <code class="out-command">
                {compares && before && before.content.command !== command ? (
                  <Changes was={before.content.command} now={command} />
                ) : (
                  command
                )}
              </code>
            </pre>
          </Folded>
        </div>
      </Page>
    </CommentingContext.Provider>
  );
}

function Folded({
  name,
  title,
  children,
}: {
  name: string;
  title: string;
  children: ComponentChildren;
}) {
  const [open, setOpen] = useKept(name, false);
  return (
    <details class="out-folded" open={open} onToggle={(event) => setOpen(event.currentTarget.open)}>
      <summary>{title}</summary>
      {children}
    </details>
  );
}

/** That it is another one than the person may have read, and whether they see what changed in it. */
function Again({
  before,
  version,
  compares,
  onCompare,
}: {
  before: TextVersion;
  version: TextVersion;
  compares: boolean;
  onCompare: (compares: boolean) => void;
}) {
  const others = othersChanged(before.content, version.content);
  return (
    <div class="out-again">
      <span>
        <strong>{version.author.kind === "human" ? "You changed it" : "New version"}</strong>
        {compares && `, compared with version ${before.number}`}
      </span>
      <button
        type="button"
        class="link"
        aria-pressed={compares}
        onClick={() => onCompare(!compares)}
      >
        {compares ? "Hide what changed" : "Show what changed"}
      </button>
      {compares && others.length > 0 && <p>Also changed: {others.join(", ")}.</p>}
    </div>
  );
}
