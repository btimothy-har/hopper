import type { OutboxStage, Person } from "../../src/wire";
import type { Workspace } from "../browser/workspace";
import {
  ANSWERS,
  besides,
  MAIL,
  NOTES_BEFORE,
  NOTES_NOW,
  PHOTOS,
  REMARKS_AGAIN,
  REPLY,
  REPLY_AGAIN,
  REVIEW,
  REVIEW_REMARKS,
} from "./outbox-texts";
import { fileTickets } from "./outbox-tickets";

// Plays the outbox. Nothing is sent anywhere, and the agents answer with what is written here.

const SHOP = "/work/tea-shop";
const NOTES = "/work/field-notes";
const MINUTE = 60_000;
const SENDING = 1200;
const REWRITING = 6000;

const operator = (n: number, name: string): Person => ({
  kind: "operator",
  agent_id: `ag_${n}`,
  floor_id: "fl_1",
  job: { id: `jb_${n}`, name },
});
const FOREMAN: Person = { kind: "foreman", agent_id: "ag_1", floor_id: "fl_1" };
const HERON = operator(3, "heron");
const KESTREL = operator(2, "kestrel");

/** It is given the text and its remarks as JSON, and makes GitHub's form of them. */
const REVIEW_COMMAND = `jq '{event: "REQUEST_CHANGES", body: .text, comments: [.remarks[] | {path, line: .last, side, body: .text}]}' |
gh api repos/example/tea-shop/pulls/63/reviews --input -`;

const ORDER = "Order for 200 notebooks";
const REPLY_TITLE = "Reply about the islands";

/** A text of every kind: a reply, a review, answers, something long, a mail, and one for each way it can end. */
export function fillOutbox(workspace: Workspace): void {
  const ago = (minutes: number) => Date.now() - minutes * MINUTE;
  const tickets = fileTickets(
    workspace,
    { shop: SHOP, notes: NOTES },
    { foreman: FOREMAN, heron: HERON, kestrel: KESTREL },
  );
  const texts = besides(tickets);
  const { outbox } = workspace;
  const comment = (issue: number) =>
    `gh issue comment ${issue} --repo example/tea-shop --body-file -`;

  const done = (
    minutes: number,
    title: string,
    to: string,
    text: string,
    stage: (at: number) => OutboxStage,
  ) => {
    const made = { ...texts.photos, title, to, text, command: comment(49), at: ago(minutes + 20) };
    outbox.set(SHOP, outbox.add(SHOP, 7, KESTREL, made), stage(ago(minutes)));
  };
  done(130, "Reply about the photos", "Ana Brook", PHOTOS, (at) => {
    const said = "https://github.com/example/tea-shop/issues/49#issuecomment-1";
    return { state: "sent", at, told: { by: "command", said } };
  });
  done(1500, "Ask for a photo of the shelf", "Ana Brook", "Could you send one?", (at) => ({
    state: "refused",
    at,
    why: "We have one.",
  }));
  done(33, "Tell Ana about the old photos", "Ana Brook", PHOTOS, (at) => ({
    state: "unknown",
    at,
    because: "took_too_long",
    said: "",
  }));

  const taken = outbox.add(SHOP, 3, HERON, {
    title: "Ask how many packets are few",
    to: "Tomas Reed",
    context: "Asks Tomas whether *few left* should begin at five packets or at ten.",
    text: "Hello Tomas, is five packets few for you, or ten?",
    at: ago(200),
  });
  const place = { on: "text", first: 1, last: 1 } as const;
  const text = "We settled on five. Tell him so, and do not ask.";
  outbox.comment(SHOP, taken, { version: 1, place, text });
  outbox.set(SHOP, taken, { state: "taken_back", at: ago(180) });

  outbox.add(SHOP, tickets.islands, HERON, {
    ...texts.reply,
    title: REPLY_TITLE,
    to: "Mika Sund",
    text: REPLY,
    command: comment(57),
    at: ago(4),
  });
  outbox.add(SHOP, tickets.review, KESTREL, {
    ...texts.review,
    title: "Review of pull request 63",
    to: "Tomas Reed",
    text: REVIEW,
    remarks: REVIEW_REMARKS,
    command: REVIEW_COMMAND,
    at: ago(22),
  });
  outbox.add(SHOP, 2, HERON, {
    ...texts.answers,
    title: "Answers on pull request 58",
    to: "Nora Lind",
    text: "",
    remarks: ANSWERS,
    command: "answer-review example/tea-shop 58",
    at: ago(12),
  });
  const news = outbox.add(SHOP, tickets.release, FOREMAN, {
    ...texts.release,
    title: "What is new in 2.4",
    to: "GitHub release 2.4",
    text: NOTES_BEFORE,
    command: "gh release create v2.4 --repo example/tea-shop --title 2.4 --notes-file -",
    at: ago(75),
  });
  outbox.rewrite(SHOP, news, { text: NOTES_NOW, at: ago(9) });
  outbox.add(NOTES, tickets.printing, FOREMAN, {
    ...texts.mail,
    title: ORDER,
    to: "Ms Marsh, Hillside Print",
    text: MAIL,
    command: "send-mail --from notes@example.com --to orders@hillside.example",
    last_line: false,
    at: ago(51),
  });
}

/** Goes on with what was approved or sent back. The order fails the first time, so that one can see how that looks. */
export function playOutbox({ outbox }: Workspace): void {
  const step = () => {
    const now = Date.now();
    for (const { worksite, number, title, standing, stop_within } of outbox.texts()) {
      const { stage, approvals } = standing;
      if (stage.state === "approved" && stop_within === 0) {
        outbox.set(worksite, number, { state: "sending", at: now });
      } else if (stage.state === "sending" && now - stage.at > SENDING) {
        const hasFailed = title === ORDER && approvals === 1;
        const said = hasFailed
          ? "send-mail: mail.example.com did not let notes@example.com in: the password is too old"
          : "https://github.com/example/tea-shop#sent";
        const told = { by: "command", said: title === ORDER && !hasFailed ? "" : said } as const;
        outbox.set(worksite, number, { state: hasFailed ? "not_sent" : "sent", at: now, told });
      } else if (stage.state === "returned" && now - stage.at > REWRITING) {
        rewrite(worksite, number);
      }
    }
  };
  const rewrite = (worksite: string, number: number) => {
    const { text, versions, comments } = outbox.detail(worksite, number);
    const { number: version, content } = versions.at(-1) ?? versions[0] ?? {};
    if (!content) return;
    const isAbout = (at: number) =>
      comments.some(
        (one) => one.version === version && one.place.on === "remark" && one.place.number === at,
      );
    const remarks = content.remarks.map((remark, index) => {
      const words = REMARKS_AGAIN[`${remark.path} ${remark.first}`];
      return words && isAbout(index + 1) ? { ...remark, text: words } : remark;
    });
    const words = text.title === REPLY_TITLE ? REPLY_AGAIN : content.text;
    outbox.rewrite(worksite, number, { text: words, remarks });
  };
  setInterval(step, 250);
}
