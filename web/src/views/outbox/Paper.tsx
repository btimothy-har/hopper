import type { ComponentChildren } from "preact";
import { useMemo, useRef } from "preact/hooks";
import {
  partsChanged,
  type Row,
  remarksChanged,
  surroundingsChanged,
  whereIs,
  wordsChanged,
} from "../../changes";
import { AsWritten, Markdown } from "../../markdown";
import { lastLine, linesOf } from "../../outbox";
import { type Part, partsOf, remarkKey, versionSubject } from "../../parts";
import type { Remark, TextVersion } from "../../wire";
import { coloured } from "../walkthrough/colours";
import { Places, useChoosing } from "../walkthrough/Places";
import type { Editing } from "./editing";

/** The same on both sides is as it was. */
const unchanged = <Of,>(all: Of[]): Row<Of>[] => all.map((one) => ({ now: one, was: one }));

/** The text as its readers see it. Without a worksite: a `#12` in it is a number of where it goes. */
export function Paper({
  version,
  before,
  open,
}: {
  version: TextVersion;
  /** What it is compared with, where that is wanted. */
  before: TextVersion | undefined;
  /** Whether it can be commented on. */
  open: boolean;
}) {
  const { text, remarks } = version.content;
  const parts = useMemo(() => partsOf(text), [text]);
  const subject = useMemo(() => versionSubject(version, parts), [version, parts]);
  const textRows = useMemo(
    () => (before ? partsChanged(partsOf(before.content.text), parts) : unchanged(parts)),
    [before, parts],
  );
  const remarkRows = before ? remarksChanged(before.content.remarks, remarks) : unchanged(remarks);
  const line = lastLine(version);
  const last = line && <p class="paper-last">{line}</p>;
  return (
    <article class={open ? "paper open" : "paper"} aria-label="The text">
      <Places subject={subject}>
        {textRows.map((row, index) => {
          const part = row.now ?? row.was;
          const isPoint = part.isPoint && row.now === row.was;
          const words = <PartWords part={part} was={row.was?.text} now={row.now?.text} />;
          if (!row.now) {
            return (
              <div key={`gone ${index}`} class="part">
                {words}
              </div>
            );
          }
          return (
            <PartRow
              key={part.key}
              name={part.key}
              about={`“${short(part.text)}”`}
              open={open}
              isFirst={part === parts[0]}
              isPoint={isPoint}
            >
              {words}
            </PartRow>
          );
        })}
        {text && last}
        {remarkRows.map(({ now, was }, index) => {
          const remark = now ?? was;
          const above = remarkRows[index - 1];
          const number = now ? remarks.indexOf(now) + 1 : 0;
          const words =
            now?.text === was?.text ? (
              <Markdown text={remark.text} whole={remark.text} />
            ) : (
              <Changes was={was?.text} now={now?.text} />
            );
          return (
            <RemarkFrame
              key={now ? number : `gone ${index}`}
              remark={remark}
              isNext={remark.path === (above?.now ?? above?.was)?.path}
            >
              {now && was && now !== was && <Surroundings was={was} now={now} />}
              {now ? (
                <PartRow
                  name={remarkKey(number)}
                  about={`remark ${number}`}
                  open={open}
                  isFirst={parts.length === 0 && number === 1}
                >
                  {words}
                </PartRow>
              ) : (
                <div class="part">{words}</div>
              )}
              {!text && now && last}
            </RemarkFrame>
          );
        })}
      </Places>
    </article>
  );
}

/** The same with a field for everything that the person can word anew. */
export function EditedPaper({ editing: { words, version, write } }: { editing: Editing }) {
  // The field stays while it is emptied, also where the agent took the text out meanwhile.
  const hasText = useRef(false);
  if (!words) return null;
  const { text, remarks } = version.content;
  if (text || words.text) hasText.current = true;
  return (
    <article class="paper" aria-label="The text">
      {hasText.current && (
        <WordsField label="The text" value={words.text} onWrite={(text) => write({ text })} />
      )}
      {remarks.map((remark, index) => (
        <RemarkFrame key={index} remark={remark} isNext={remark.path === remarks[index - 1]?.path}>
          <WordsField
            label={`Remark ${index + 1}, at line ${remark.first} of ${remark.path}`}
            value={words.remarks[index] ?? remark.text}
            onWrite={(own) =>
              write({
                remarks: remarks.map((_, at) => (at === index ? own : (words.remarks[at] ?? ""))),
              })
            }
          />
        </RemarkFrame>
      ))}
      {words.homeless?.map(({ where, text }, index) => (
        <section key={index} class="remark part" aria-label="Your words for a remark that is gone">
          <p class="quiet">
            Your words at {where}. The agent took that remark out, so they are not saved with the
            text:
          </p>
          <AsWritten text={text} />
        </section>
      ))}
    </article>
  );
}

const WordsField = ({
  label,
  value,
  onWrite,
}: {
  label: string;
  value: string;
  onWrite: (text: string) => void;
}) => (
  <textarea
    class="paper-edit"
    aria-label={label}
    placeholder="Left out"
    // For a browser that does not fit it to its words.
    rows={Math.min(24, value.split("\n").length + 1)}
    value={value}
    onInput={({ currentTarget }) => onWrite(currentTarget.value)}
  />
);

/** What is said at some lines of a file, under them. */
function RemarkFrame({
  remark,
  isNext,
  children,
}: {
  remark: Remark;
  /** The one above is in the same file, which has said its name. */
  isNext: boolean;
  children: ComponentChildren;
}) {
  return (
    <div class="remark">
      {!isNext && <h3>{remark.path}</h3>}
      <Lines remark={remark} />
      {remark.answers && <Question of={remark.answers} />}
      {children}
    </div>
  );
}

/** Something that can be pressed to comment on it, with the comments under it. */
function PartRow({
  name,
  about,
  open,
  isFirst,
  isPoint = false,
  children,
}: {
  name: string;
  /** What it is, for a screen reader. */
  about: string;
  open: boolean;
  /** The Tab key comes to the first one, and the arrow keys go on from there. */
  isFirst: boolean;
  isPoint?: boolean;
  children: ComponentChildren;
}) {
  const { lookOf, under } = useChoosing();
  return (
    <>
      <div
        class={["part", isPoint && "point", lookOf(name)].filter(Boolean).join(" ")}
        data-place={name}
      >
        {children}
        {open && (
          <button
            type="button"
            class="place-button part-button"
            aria-label={`Comment on ${about}`}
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

interface WasAndNow {
  was: string | undefined;
  now: string | undefined;
}

function PartWords({ part, was, now }: WasAndNow & { part: Part }) {
  if (was !== now) return <Changes was={was} now={now} />;
  if (part.isAddress) return <AsWritten text={part.text} />;
  return <Markdown text={part.drawn} whole={part.text} from={part.count} />;
}

/** Where a remark was, and what it was about, if that is not as it is now. */
function Surroundings({ was, now }: { was: Remark; now: Remark }) {
  const { isMoved, hasOtherCode, hasOtherQuestion } = surroundingsChanged(was, now);
  if (!isMoved && !hasOtherCode && !hasOtherQuestion) return null;
  return (
    <div class="remark-was">
      {isMoved && <p>This was at {whereIs(was)}.</p>}
      {hasOtherCode && (
        <>
          <p>The code was:</p>
          <Lines remark={was} />
        </>
      )}
      {hasOtherQuestion &&
        (was.answers ? (
          <>
            <p>It answered:</p>
            <Question of={was.answers} />
          </>
        ) : (
          <p>It answered nobody.</p>
        ))}
    </div>
  );
}

const Question = ({ of: { who, text } }: { of: NonNullable<Remark["answers"]> }) => (
  <blockquote class="remark-answers">
    <strong>{who}</strong>
    <Markdown text={text} whole={text} />
  </blockquote>
);

export function Changes({ was = "", now = "" }: WasAndNow) {
  const pieces = useMemo(() => wordsChanged(was, now), [was, now]);
  return (
    <span class="changes as-written">
      {pieces.map(({ is, text }, index) => {
        if (is === "same") return text;
        const Mark = is === "gone" ? "del" : "ins";
        return (
          <Mark key={index} class={/^\n+$/.test(text) ? "line-break" : undefined}>
            {text}
          </Mark>
        );
      })}
    </span>
  );
}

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
