import type { ComponentChildren } from "preact";
import { useEffect, useState } from "preact/hooks";
import { actOnText } from "../../data/outbox";
import { useDraft } from "../../drafts";
import { agentName, isOpen, linkIn } from "../../outbox";
import { Failure, Field, FormDialog, useSending } from "../../ui/Dialog";
import type { ActOnText, OutboxText, Told, Unsure } from "../../wire";
import { clock } from "../../words";
import type { Editing } from "./editing";

const UNSURE: Record<Unsure, string> = {
  no_answer: "The command could not tell.",
  took_too_long: "The command took too long.",
  cut_off: "The command was cut off.",
  moved: "The worksite was moved here while the command ran.",
};

/** What can be done with a text now, or what became of it. `version` is the one on the screen. */
export function Foot({
  text,
  version,
  editing,
  isPaused,
  onRead,
}: {
  text: OutboxText;
  version: number;
  editing: Editing;
  /** Other buttons came just now, and take no press yet. */
  isPaused: boolean;
  onRead: (version: number) => void;
}) {
  const { worksite, number, standing } = text;
  const { stage, approvals } = standing;
  const agent = agentName(text.author);
  const [refusing, setRefusing] = useState(false);
  const act = (what: ActOnText) => actOnText(worksite, number, what);

  const approve = (name: string, look = "strong") => (
    <>
      {text.unsent > 0 ? (
        <Press key="back" look="strong" action={() => act({ action: "send_back" })}>
          Send back
        </Press>
      ) : (
        <Press
          key="approve"
          look={look}
          action={() => act({ action: "approve", version, approvals })}
        >
          {name}
        </Press>
      )}
      <button type="button" class="button" onClick={editing.begin}>
        Edit
      </button>
      <button type="button" class="button" onClick={() => setRefusing(true)}>
        Don’t send
      </button>
    </>
  );

  const [news, buttons] = ((): [ComponentChildren, ComponentChildren?] => {
    if (version !== standing.version) {
      return [
        <p>
          <strong>Version {standing.version} is here.</strong> You read version {version}.
        </p>,
        <button type="button" class="button strong" onClick={() => onRead(standing.version)}>
          Read it
        </button>,
      ];
    }
    switch (stage.state) {
      case "waiting":
        return [null, approve("Approve and send")];
      case "returned":
        return [
          <p>
            <strong>Back with {agent}.</strong> The new version comes here.
          </p>,
          approve("Approve and send", ""),
        ];
      case "approved":
        return [
          <p>
            <strong>
              Goes out <Seconds text={text} />
            </strong>
          </p>,
          <Press action={() => act({ action: "stop" })}>Stop, not yet</Press>,
        ];
      case "sending":
        return [<p>Sending…</p>];
      case "sent":
        return [<Sent at={stage.at} told={stage.told} />];
      case "not_sent":
        return [
          stage.told.by === "person" ? (
            <p>
              <strong>You said that it was not sent.</strong>
            </p>
          ) : (
            <div class="out-failed">
              <strong>The command failed, so it was probably not sent.</strong>{" "}
              <Output said={stage.told.said} lead="This is what it said:" none="It said nothing." />
            </div>
          ),
          approve("Send it again"),
        ];
      case "unknown": {
        const settle = (was_sent: boolean) => () => act({ action: "settle", approvals, was_sent });
        return [
          <div class="out-failed">
            <strong>Nobody knows whether it was sent. Look there first.</strong>{" "}
            {UNSURE[stage.because]} <Output said={stage.said} lead="Until then it said:" />
          </div>,
          <>
            <Press action={settle(true)}>It was sent</Press>
            <Press action={settle(false)}>It was not sent</Press>
          </>,
        ];
      }
      case "refused":
        return [
          <p>
            <strong>You said no,</strong> and {agent} has been told.
          </p>,
        ];
      case "taken_back":
        return [
          <p>
            <strong>Taken back</strong> by the agent.
          </p>,
          text.unsent > 0 && (
            <Press look="strong" action={() => act({ action: "send_back" })}>
              Send comments
            </Press>
          ),
        ];
    }
  })();

  return (
    <div class="out-foot">
      <div class="out-news" role="status">
        {news}
        {version === standing.version && editing.hasAside && isOpen(stage) && (
          <p>Your own words are kept. Edit goes on with them.</p>
        )}
      </div>
      {buttons && <Buttons isPaused={isPaused}>{buttons}</Buttons>}
      {refusing && (
        <RefuseDialog
          title={text.title}
          draft={`outbox:${worksite}:${number}:why`}
          agent={agent}
          onRefuse={(why) => act({ action: "refuse", why })}
          onClose={() => setRefusing(false)}
        />
      )}
    </div>
  );
}

const Buttons = ({ isPaused, children }: { isPaused: boolean; children: ComponentChildren }) => (
  <fieldset class="buttons" disabled={isPaused}>
    {children}
  </fieldset>
);

/** While the person edits. */
export function EditFoot({
  editing,
  newest,
  isPaused,
}: {
  editing: Editing;
  newest: number;
  isPaused: boolean;
}) {
  const { isLate, putAside, drop, save } = editing;
  const { sending, failure, send } = useSending(save);
  return (
    <div class="out-foot">
      <div class="out-news" role="status">
        {isLate && (
          <p>
            <strong>Version {newest} came while you were writing.</strong> Your words are kept. Read
            it first, and then go on.
          </p>
        )}
      </div>
      {!isLate && <Failure message={failure} />}
      <Buttons isPaused={isPaused}>
        {isLate ? (
          <button type="button" class="button strong" onClick={putAside}>
            Read version {newest}
          </button>
        ) : (
          <button
            type="button"
            class="button strong"
            disabled={sending}
            onClick={() => void send()}
          >
            Save
          </button>
        )}
        <button type="button" class="button" disabled={sending} onClick={drop}>
          Cancel
        </button>
      </Buttons>
    </div>
  );
}

/**
 * A button that decides. Another one comes in its place, and the second press of a double click is not meant for that:
 * it would send what was just stopped.
 */
function Press({
  look = "",
  action,
  children,
}: {
  look?: string;
  action: () => Promise<void>;
  children: string;
}) {
  const { sending, failure, send } = useSending(action);
  return (
    <>
      <Failure message={failure} />
      <button
        type="button"
        class={`button ${look}`}
        disabled={sending}
        onClick={({ detail }) => {
          if (detail < 2) void send();
        }}
      >
        {children}
      </button>
    </>
  );
}

/** When each answer came, by this device's clock. The text can be drawn anew without being read anew. */
const readAt = new WeakMap<OutboxText, number>();

/** How long it can still be stopped. */
function Seconds({ text }: { text: OutboxText }) {
  if (!readAt.has(text)) readAt.set(text, performance.now());
  const until = (readAt.get(text) ?? 0) + (text.stop_within ?? 0);
  const [now, setNow] = useState(() => performance.now());
  useEffect(() => {
    const timer = setInterval(() => setNow(performance.now()), 200);
    return () => clearInterval(timer);
  }, []);
  const left = Math.ceil((until - now) / 1000);
  return <>{left > 0 ? `in ${left}…` : "now…"}</>;
}

function Sent({ at, told }: { at: number; told: Told }) {
  if (told.by === "person") {
    return (
      <p>
        <strong>You said that it was sent.</strong>
      </p>
    );
  }
  const link = linkIn(told.said);
  return (
    <p>
      <strong>Sent</strong> at {clock(at)}.{" "}
      {link && (
        <a href={link.href} target="_blank" rel="noopener noreferrer">
          See it on {link.host} ↗
        </a>
      )}
    </p>
  );
}

const Output = ({ said, lead, none = "" }: { said: string; lead: string; none?: string }) => (
  <>
    {said ? lead : none}
    {said && <pre>{said}</pre>}
  </>
);

function RefuseDialog({
  title,
  draft,
  agent,
  onRefuse,
  onClose,
}: {
  title: string;
  /** The name that the reason is kept under, until the text is refused. */
  draft: string;
  agent: string;
  onRefuse: (why: string) => Promise<void>;
  onClose: () => void;
}) {
  const [{ text: why }, keep] = useDraft(draft);
  return (
    <FormDialog
      title={`Don’t send “${title}”?`}
      submit="Don’t send"
      onClose={onClose}
      onSubmit={async () => {
        await onRefuse(why.trim());
        keep({ text: "" });
      }}
    >
      <Field label="Why not?" hint={`For ${agent} alone. You can leave it empty.`}>
        <textarea
          rows={2}
          value={why}
          onInput={({ currentTarget }) => keep({ text: currentTarget.value })}
        />
      </Field>
    </FormDialog>
  );
}
