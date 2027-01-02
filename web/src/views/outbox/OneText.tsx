import type { ComponentChildren } from "preact";
import { queries, useQuery } from "../../data";
import { Markdown } from "../../markdown";
import { lastLine, linesOf } from "../../outbox";
import type { OpenText } from "../../route";
import { Loaded } from "../../ui/Loaded";
import { Page } from "../../ui/Shell";
import type { OutboxDetail, Remark, TextVersion } from "../../wire";
import { coloured } from "../walkthrough/colours";
import { Foot } from "./Foot";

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
  const detail = answer.data;
  const version = detail?.versions.at(-1);
  return (
    <Page
      title={version?.content.title ?? `O${number}`}
      titled={titled}
      back={back}
      tools={tools}
      foot={detail && version && <Foot text={detail.text} version={version.number} />}
    >
      <Loaded answer={answer}>
        {(held) => version && <Judged detail={held} version={version} />}
      </Loaded>
    </Page>
  );
}

/** All that the person needs to judge it. */
function Judged({ detail: { text }, version }: { detail: OutboxDetail; version: TextVersion }) {
  const { worksite } = text;
  const { to, context, evidence, command } = version.content;
  return (
    <div class="out">
      <p class="out-to">To {to}</p>
      <div class="out-context">
        <Markdown text={context} worksite={worksite} />
      </div>
      <Paper version={version} />
      {evidence && (
        <details class="out-evidence">
          <summary>Supporting evidence</summary>
          <Markdown text={evidence} worksite={worksite} />
        </details>
      )}
      <details class="out-command">
        <summary>The command that sends it</summary>
        <pre>
          <code>{command}</code>
        </pre>
      </details>
    </div>
  );
}

/** The text as its readers see it. Without a worksite: a `#12` in it is a number of where it goes. */
function Paper({ version }: { version: TextVersion }) {
  const { text, remarks } = version.content;
  const line = lastLine(version);
  const last = line && <p class="paper-last">{line}</p>;
  return (
    <article class="paper" aria-label="The text">
      {text && (
        <>
          <div class="part">
            <Markdown text={text} />
          </div>
          {last}
        </>
      )}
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
          <div class="part">
            <Markdown text={remark.text} />
          </div>
          {!text && last}
        </div>
      ))}
    </article>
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
