import { useEffect, useRef } from "preact/hooks";
import { Field } from "../ui/Dialog";
import type { SettingsResponse } from "../wire";

export type NumberName = "check_minutes" | "leftover_days" | "backups" | "log_days";
/** What the person wrote and did not save yet. */
export type Numbers = Partial<Record<NumberName, string>>;

export const NUMBERS: { name: NumberName; label: string; least: number; hint: string }[] = [
  {
    name: "check_minutes",
    label: "Minutes a check may take",
    least: 1,
    hint: "A check of a Blueprint's step that takes longer is given up, and the blueprint waits for an answer.",
  },
  {
    name: "leftover_days",
    label: "Days a leftover branch or worktree stays",
    least: 0,
    hint: "Counted from when an agent's branch or worktree was last used. 0 keeps them all.",
  },
  {
    name: "backups",
    label: "Daily backups to keep",
    least: 0,
    hint: "A lower number removes the oldest ones. 0 makes no new ones and leaves those there are.",
  },
  {
    name: "log_days",
    label: "Days of the request log to keep",
    least: 1,
    hint: "A lower number removes the oldest days.",
  },
];

/** A number that cannot be saved. */
export interface WrongNumber {
  name: NumberName;
  why: string;
}

export function wrongNumber(numbers: Numbers): WrongNumber | null {
  for (const { name, label, least } of NUMBERS) {
    const text = numbers[name];
    if (text === undefined) continue;
    const number = Number(text);
    if (text.trim() === "" || !Number.isInteger(number) || number < least) {
      return { name, why: `"${label}" has to be a whole number, ${least} or more.` };
    }
  }
  return null;
}

export function Upkeep({
  settings,
  numbers,
  wrong,
  locked,
  onChange,
}: {
  settings: SettingsResponse;
  numbers: Numbers;
  /** The one that kept the settings from being saved. The person is led to it. */
  wrong: WrongNumber | null;
  locked: boolean;
  onChange: (name: NumberName, text: string) => void;
}) {
  const wrongField = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (wrong) wrongField.current?.focus();
  }, [wrong]);
  return (
    <>
      <fieldset class="settings-group area" disabled={locked}>
        <legend>Upkeep</legend>
        {NUMBERS.map(({ name, label, least, hint }) => (
          <Field key={name} label={label} hint={hint}>
            <input
              ref={wrong?.name === name ? wrongField : null}
              type="number"
              inputMode="numeric"
              min={least}
              step={1}
              aria-invalid={wrong?.name === name}
              value={numbers[name] ?? settings[name]}
              onInput={(event) => onChange(name, event.currentTarget.value)}
            />
          </Field>
        ))}
      </fieldset>
      <OnlyInTheFile settings={settings} />
    </>
  );
}

function OnlyInTheFile({ settings }: { settings: SettingsResponse }) {
  return (
    <section class="settings-group" aria-labelledby="settings-file">
      <h2 id="settings-file">Only in the file</h2>
      <p>
        These are changed in <code>{settings.file}</code> on the machine that Hopper runs on. A
        wrong port or name would lock you out of this page.
      </p>
      <dl class="facts">
        <div>
          <dt>
            Port (<code>port</code>)
          </dt>
          <dd>{settings.port}. A change needs a restart</dd>
        </div>
        <div>
          <dt>
            Other names it is reached under (<code>hosts</code>)
          </dt>
          <dd>{settings.hosts.join(", ") || "None"}. A change needs a restart</dd>
        </div>
      </dl>
    </section>
  );
}
