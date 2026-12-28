import type { ComponentChildren } from "preact";
import { useCallback, useMemo, useState } from "preact/hooks";
import { api, queries, useQuery } from "../data";
import { Markdown } from "../markdown";
import { POLL, usePolling } from "../polling";
import { type Item, itemsOf, withMore } from "../transcript";
import { Time } from "../ui/bits";
import { Failure } from "../ui/Dialog";
import type { Agent, AgentId, TranscriptEntry, TranscriptResponse, WorksiteKey } from "../wire";
import { type CheckRun, clock, lengthWords, personName } from "../words";
import { FromTheEnd } from "./Conversation";

const SHOWN = 200;

type ReadPage = (from: string | null) => Promise<TranscriptResponse>;

/** What was said and done in the session of an agent, as it goes on. */
export function Transcript({ id, agent }: { id: AgentId; agent: Agent }) {
  const page = useCallback<ReadPage>((from) => api.transcript(id, from), [id]);
  return <Entries page={page} speaker={personName(agent.person)} worksite={agent.worksite} />;
}

/** What a Checker did in one run of a check. */
export function CheckRecord({
  blueprint,
  run,
  worksite,
  onClose,
}: {
  blueprint: number;
  run: CheckRun;
  worksite: WorksiteKey;
  onClose: () => void;
}) {
  const page = useCallback<ReadPage>(
    (from) => api.checkRecord(blueprint, run.step, run.run, from),
    [blueprint, run.step, run.run],
  );
  return (
    <section class="session-body" aria-label="What the Checker did">
      <Entries
        page={page}
        speaker="Checker"
        worksite={worksite}
        before={
          <>
            <div class="check-record">
              <h2>
                What the Checker did: step {run.step}, look {run.look}
              </h2>
              <p class="quiet">
                Keys are hidden by their form or by the name beside them. One of an unknown form can
                get through, so look before you pass this on.
              </p>
              <button type="button" class="button" onClick={onClose}>
                Back to the session
              </button>
            </div>
            <TimeWentOn blueprint={blueprint} run={run} />
          </>
        }
      />
    </section>
  );
}

const FromTheStart = ({ children }: { children: ComponentChildren }) => (
  <div class="from-the-start">{children}</div>
);

/** What the time of a run went on. Why there is none is what the record says as well, so nothing is said twice. */
function TimeWentOn({ blueprint, run }: { blueprint: number; run: CheckRun }) {
  const account = useQuery(queries.checkAccount(blueprint, run.step, run.run)).data;
  if (!account || account.calls === 0) return null;
  const { longest, tools, unanswered } = account;
  return (
    <details class="time-went-on" open>
      <summary>What its time went on</summary>
      {longest.length > 0 && (
        <>
          <h3>Longest calls</h3>
          <ol>
            {longest.map((row, at) => (
              <li key={at}>
                {tookWords(row.ms)}: <CallName {...row} />
                {row.calls > 1 && `, run ${row.calls} times`}
              </li>
            ))}
          </ol>
          <h3>Each tool</h3>
          <ul>
            {tools.map((tool) => (
              <li key={tool.tool}>
                {tookWords(tool.ms)}: <code>{tool.tool}</code>, {tool.calls}{" "}
                {tool.calls === 1 ? "call" : "calls"}
              </li>
            ))}
          </ul>
        </>
      )}
      {account.overlaps && (
        <p class="quiet">
          Calls ran at the same time, so these can add up to more than the check took.
        </p>
      )}
      {unanswered.length > 0 && (
        <>
          <h3>No answer in the record</h3>
          <p class="quiet">Nobody knows how long these took, or whether one of them was cut off.</p>
          <ul>
            {unanswered.map((call, at) => (
              <li key={at}>
                <CallName {...call} />
                {call.before_end_ms !== null &&
                  `, began ${lengthWords(call.before_end_ms)} before the end`}
              </li>
            ))}
          </ul>
        </>
      )}
    </details>
  );
}

const tookWords = (ms: number | null) => (ms === null ? "Time not known" : lengthWords(ms));

/** A command says by itself what it is. Of another call, the tool does. */
const CallName = (call: { tool: string; about: string; is_command: boolean }) => (
  <code>{call.is_command ? call.about : `${call.tool} ${call.about}`}</code>
);

function Entries({
  page,
  speaker,
  worksite,
  before,
}: {
  page: ReadPage;
  /** Who says what is said. */
  speaker: string;
  worksite: WorksiteKey;
  /** What comes first when all of it is over. The page then opens at its beginning, and not at its end. */
  before?: ComponentChildren;
}) {
  const [entries, setEntries] = useState<readonly TranscriptEntry[] | null>(null);
  const [shown, setShown] = useState(SHOWN);
  const read = useMemo(() => {
    let next: string | null = null;
    let caughtUp = false;
    return async (stopped: () => boolean) => {
      const answer = await page(next);
      if (stopped()) return POLL;
      next = answer.next;
      setEntries((held) => withMore(held ?? [], answer));
      // Page after page up to the end, and calmly from then on, however much the agent writes.
      if (answer.fresh) caughtUp = false;
      if (answer.entries.length === 0) caughtUp = true;
      return caughtUp ? POLL : 0;
    };
  }, [page]);
  const failure = usePolling(read);
  const items = useMemo(() => itemsOf(entries ?? []), [entries]);
  const from = Math.max(0, items.length - shown);
  const Scroller = before === undefined ? FromTheEnd : FromTheStart;

  return (
    <div class="session-body">
      <Failure message={failure} />
      {entries === null && !failure && <p class="loading">Loading…</p>}
      <Scroller>
        {before}
        {from > 0 && (
          <div class="older">
            <button type="button" class="button" onClick={() => setShown(shown + SHOWN)}>
              Show earlier entries
            </button>
          </div>
        )}
        {entries !== null && items.length === 0 && (
          <p class="quiet session-empty">Nothing has happened in this session yet.</p>
        )}
        <ol class="transcript" aria-label="Session">
          {items.slice(from).map((item, index) => (
            // Entries are only ever added at the end, so a place in the list is a name.
            <li key={from + index} class={`entry entry-${item.kind}`}>
              <Entry item={item} speaker={speaker} worksite={worksite} />
            </li>
          ))}
        </ol>
      </Scroller>
    </div>
  );
}

const At = ({ at }: { at: number | null }) =>
  at === null ? null : <Time at={at}>{clock(at)}</Time>;

/** How long a call ran, where both ends are known. */
function lengthOf({ at, result }: Extract<Item, { kind: "called" }>): string {
  if (at === null || !result || result.at === null) return "";
  return `, ${lengthWords(result.at - at)}`;
}

function Entry({
  item,
  speaker,
  worksite,
}: {
  item: Item;
  speaker: string;
  worksite: WorksiteKey;
}) {
  switch (item.kind) {
    case "told":
    case "said":
      return (
        <>
          <p class="post-head">
            <strong>{item.kind === "told" ? "Told" : speaker}</strong> <At at={item.at} />
          </p>
          <Markdown text={item.text} worksite={worksite} />
        </>
      );
    case "thought":
      return (
        <details>
          <summary>
            Thought <At at={item.at} />
          </summary>
          <Markdown text={item.text} worksite={worksite} />
        </details>
      );
    case "shortened":
      return (
        <details>
          <summary>
            The conversation was shortened <At at={item.at} />
          </summary>
          <Markdown text={item.summary} worksite={worksite} />
        </details>
      );
    case "called":
      return (
        <details>
          <summary>
            <code>{item.tool}</code>{" "}
            <span class={item.result?.failed ? "failure" : "quiet"}>
              {item.result ? (item.result.failed ? "failed" : "done") : "no answer yet"}
              {lengthOf(item)}
            </span>{" "}
            <At at={item.at} />
          </summary>
          <pre>{JSON.stringify(item.arguments, null, 2)}</pre>
          {item.result && <pre>{item.result.text}</pre>}
        </details>
      );
    case "returned":
      return (
        <details>
          <summary>
            An answer to an earlier call <At at={item.at} />
          </summary>
          <pre>{item.text}</pre>
        </details>
      );
    case "failed":
      return (
        <p class="failure">
          {item.text} <At at={item.at} />
        </p>
      );
  }
}
