import type { ComponentChildren } from "preact";
import { useMemo, useRef } from "preact/hooks";
import { queries, useQuery } from "../../data";
import { Markdown } from "../../markdown";
import { isOpen, lastLine, linesOf } from "../../outbox";
import { type Part, partsOf, remarkKey, versionSubject } from "../../parts";
import type { OpenText } from "../../route";
import { Loaded } from "../../ui/Loaded";
import { Page } from "../../ui/Shell";
import type { OutboxDetail, Remark, TextVersion } from "../../wire";
import { CommentCard } from "../walkthrough/Comments";
import { coloured } from "../walkthrough/colours";
import { CommentingContext } from "../walkthrough/commenting";
import { Places, useChoosing } from "../walkthrough/Places";
import { useCommentingOnText } from "./commenting";
import { Foot } from "./Foot";
import { keyOf, useArrival, useKept } from "./kept";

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
  const version = answer.data?.versions.at(-1);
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
      page={page}
      trouble={<Loaded answer={answer}>{() => null}</Loaded>}
    />
  );
}

/** All that the person needs to judge it. */
function Judged({
  detail,
  version,
  page,
  trouble,
}: {
  detail: OutboxDetail;
  version: TextVersion;
  page: { title: string; titled: boolean; back: string; tools?: ComponentChildren };
  /** Why it could not be read again. */
  trouble: ComponentChildren;
}) {
  const { text } = detail;
  const { worksite } = text;
  const { to, context, evidence, command } = version.content;
  const open = isOpen(text.standing.stage);
  const commenting = useCommentingOnText(detail);
  const name = keyOf(text);
  const root = useRef<HTMLDivElement>(null);
  useArrival(name, root);
  // What waits on a version before this one goes along when it is sent back, so it is in sight.
  const earlier = commenting.comments.filter(
    ({ place, sent_at }) =>
      sent_at === null && "version" in place && place.version !== version.number,
  );
  return (
    <CommentingContext.Provider value={commenting}>
      <Page
        {...page}
        // A comment that is being written has its own buttons, and a phone has no room for both.
        foot={!commenting.writing && <Foot text={text} version={version.number} />}
      >
        {trouble}
        <div class="out" ref={root}>
          <p class="out-to">To {to}</p>
          <div class="out-context">
            <Markdown text={context} worksite={worksite} />
          </div>
          {earlier.length > 0 && (
            <section class="out-earlier" aria-label="Not sent, on an earlier version">
              {earlier.map((comment) => (
                <CommentCard key={comment.number} comment={comment} where={comment.label} />
              ))}
            </section>
          )}
          <Paper version={version} open={open} />
          {open && <p class="out-hint">Press a part of it to comment.</p>}
          {evidence && (
            <Folded name={`${name} evidence`} title="Supporting evidence">
              <Markdown text={evidence} worksite={worksite} />
            </Folded>
          )}
          <Folded name={`${name} command`} title="The command that sends it">
            <pre>
              <code>{command}</code>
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

/** The text as its readers see it. Without a worksite: a `#12` in it is a number of where it goes. */
function Paper({ version, open }: { version: TextVersion; open: boolean }) {
  const { text, remarks } = version.content;
  const parts = useMemo(() => partsOf(text), [text]);
  const subject = useMemo(() => versionSubject(version, parts), [version, parts]);
  const line = lastLine(version);
  const last = line && <p class="paper-last">{line}</p>;
  return (
    <article class={open ? "paper open" : "paper"} aria-label="The text">
      <Places subject={subject}>
        {parts.map((part, index) => (
          <PartRow key={part.key} name={part.key} open={open} isFirst={index === 0} part={part}>
            <Markdown text={part.drawn} from={part.count} />
          </PartRow>
        ))}
        {text && last}
        {remarks.map((remark, index) => (
          <div key={index} class="remark">
            {remark.path !== remarks[index - 1]?.path && <h3>{remark.path}</h3>}
            <Lines remark={remark} />
            {remark.answers && (
              <blockquote class="remark-answers">
                <strong>{remark.answers.who}</strong>
                <Markdown text={remark.answers.text} />
              </blockquote>
            )}
            <PartRow name={remarkKey(index + 1)} open={open} isFirst={!text && index === 0}>
              <Markdown text={remark.text} />
            </PartRow>
            {!text && last}
          </div>
        ))}
      </Places>
    </article>
  );
}

/** Something that can be pressed to comment on it, with the comments under it. */
function PartRow({
  name,
  open,
  isFirst,
  part,
  children,
}: {
  name: string;
  open: boolean;
  /** The Tab key comes to the first one, and the arrow keys go on from there. */
  isFirst: boolean;
  part?: Part;
  children: ComponentChildren;
}) {
  const { lookOf, under } = useChoosing();
  const words = part ? `“${short(part.text)}”` : `remark ${name.slice(1)}`;
  return (
    <>
      <div
        class={["part", part?.isPoint && "point", lookOf(name)].filter(Boolean).join(" ")}
        data-place={name}
      >
        {children}
        {open && (
          <button
            type="button"
            class="place-button part-button"
            aria-label={`Comment on ${words}`}
            aria-keyshortcuts="ArrowUp ArrowDown"
            tabIndex={isFirst ? 0 : -1}
          >
            +
          </button>
        )}
      </div>
      {under(name)}
    </>
  );
}

const short = (text: string) => {
  const [line = ""] = text.split("\n");
  return line.length > 40 ? `${line.slice(0, 40)}…` : line;
};

const LOOKS: Record<string, string> = { "+": "added", "-": "removed" };

/** The few lines that a remark is about. */
const Lines = ({ remark }: { remark: Remark }) => (
  <div class="lines">
    {linesOf(remark).map(({ sign, text, number }, index) => (
      <div key={index} class={`line ${LOOKS[sign] ?? ""}`}>
        <span class="line-number">{number}</span>
        <span class="line-sign">{sign}</span>
        <code>{coloured(text)}</code>
      </div>
    ))}
  </div>
);
