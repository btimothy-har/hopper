import type { HoldReason } from "../../src/wire";
import type { Hopper } from "./hopper";
import { addWorksite, CORE, expect, newestBlueprint, type Page, tell, test, write } from "./hopper";

type Step = { call: { tool: string; arguments: object } } | { write: string } | { wait: number };
const call = (tool: string, args: object): Step => ({ call: { tool, arguments: args } });
/** The words that make the fake engine do these steps, and then say something. */
const play = (steps: Step[], say?: string) => `PLAY ${JSON.stringify({ steps, say })}`;
/** The same for a Checker. It follows the script in the criteria of the step that it checks. */
const BUG = { wrong: "2 + 2 is not 5", how_to_see: "cat sum.txt", reproduced: true };
const HOLDS = [{ number: 1, result: "holds", how: "read it" }];
const finds = (report: { breaks?: object[]; fixes?: object[] }) =>
  play([], JSON.stringify({ criteria: HOLDS, goals: HOLDS, breaks: [], fixes: [], ...report }));
const HOUR = 60 * 60 * 1000;

const endStep = (step: number, result: string) => call("end_step", { step, result });
const answerB1 = (answer: "fixed" | "declined", text: string) =>
  call("answer_items", { answers: [{ item: "B1", answer, text }] });

const about = (page: Page) => page.getByRole("region", { name: "About this agent" });
/** Waits until the blueprint is held, and gives the number that an answer has to name. */
async function held(page: Page, kind: HoldReason["kind"], after = 0): Promise<number> {
  let hold = 0;
  await expect
    .poll(
      async () => {
        const blueprint = await newestBlueprint(page);
        if (blueprint?.stage !== "held" || blueprint.hold <= after) return blueprint?.stage;
        hold = blueprint.hold;
        return blueprint.because.kind;
      },
      { timeout: 30_000 },
    )
    .toBe(kind);
  return hold;
}

/** What the Foreman answers a held blueprint with. The app shows no blueprints, so nobody else is asked. */
const answers = (page: Page, hold: number, answer: string, text = "") =>
  tell(
    page,
    "Foreman",
    play([call("answer_hold", { job: "kestrel", hold, answer, ...(text && { text }) })]),
  );

/** A floor with an Operator that has claimed a ticket and filed a blueprint with these criteria, one step for each. */
async function planned(page: Page, hopper: Hopper, criteria: string[]) {
  const repository = await hopper.repository();
  await addWorksite(page, hopper, repository);
  await write(page, "Is anybody there?");
  await page.goto("/#/agents");
  await page.getByRole("link", { name: /^Foreman/ }).click();
  await expect(about(page)).toContainText(/Idle|Done/, { timeout: 30_000 });
  const files = play([
    call("act_on_ticket", { number: 1, action: "claim" }),
    call("file_blueprint", {
      goals: ["Sums are right"],
      tickets: [1],
      steps: criteria.map((one, index) => ({
        kind: "build",
        goal: `Sum ${index + 1}`,
        criteria: [one],
      })),
    }),
  ]);
  await tell(
    page,
    "Foreman",
    play([
      call("file_ticket", { title: "Add it up", body: "What is 2 + 2?" }),
      call("act_on_ticket", { number: 1, action: "promote" }),
      call("open_job", { job: "kestrel" }),
      call("assign_ticket", { number: 1, job: "kestrel", note: files, blueprint: "not_needed" }),
    ]),
  );
  await expect
    .poll(async () => (await newestBlueprint(page))?.stage, { timeout: 30_000 })
    .toBe("working");
}

test.use({ agents: "in a core" });
test.skip(!CORE, "HOPPER_TEST_CORE does not name a program that keeps terminals");

test("a blueprint with a planted bug is held, and goes on when the Foreman has it fixed", async ({
  page,
  hopper,
}) => {
  await planned(page, hopper, [finds({ breaks: [BUG] })]);
  await tell(page, "kestrel", play([endStep(1, "It is 5.")]));
  const first = async () => (await newestBlueprint(page))?.steps[0];
  // What it found is in the criterion too, since that is the Checker's script. Only the finding has a number.
  await expect.poll(async () => (await first())?.items[0]?.id, { timeout: 30_000 }).toBe("B1");
  expect((await first())?.items[0]?.evidence?.seen).toBe("reproduced");
  await tell(page, "kestrel", play([answerB1("declined", "I like 5."), endStep(1, "It is 5.")]));
  const hold = await held(page, "declined");
  // It is between the two agents: nothing in the app asks the person for it.
  await expect(page.getByRole("link", { name: /^Channels/ })).toHaveText("Channels");
  await expect(page.getByRole("link", { name: "Agents", exact: true })).toHaveText("Agents");

  // What the Foreman says is the script for the Operator's fix, and that one for the Checker's second look.
  const holds = finds({ fixes: [{ item: "B1", fixed: true, remark: "It is 4 now" }] });
  await answers(page, hold, "refuse", play([answerB1("fixed", holds), endStep(1, "It is 4.")]));
  await expect
    .poll(async () => (await newestBlueprint(page))?.stage, { timeout: 30_000 })
    .toBe("finished");
  expect((await first())?.ended?.how).toBe("passed");
  expect(JSON.stringify(await first())).toContain("It is 4 now");
});

test("a Checker that crashes or runs too long never counts as a pass", async ({ page, hopper }) => {
  await planned(page, hopper, [play([], "I crashed"), play([{ wait: HOUR + 60_000 }])]);
  const ended = async () => (await newestBlueprint(page))?.steps.map((step) => step.ended);
  await tell(page, "kestrel", play([endStep(1, "One.")]));
  const crashed = await held(page, "check_failed");
  await answers(page, crashed, "approve", "I looked myself.");
  await expect
    .poll(ended, { timeout: 30_000 })
    .toEqual([{ how: "approved", by: "foreman", text: "I looked myself." }, null]);

  await tell(page, "kestrel", play([endStep(2, "Two.")]));
  const late = await held(page, "check_failed", crashed);
  expect(JSON.stringify(await newestBlueprint(page))).toContain("in time");
  await answers(page, late, "continue");
  // The second check runs too long as well, so the blueprint is held again and not passed.
  await held(page, "check_failed", late);
  expect((await ended())?.[1]).toBeNull();
});
