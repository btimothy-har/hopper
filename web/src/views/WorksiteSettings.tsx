import type { ComponentChildren } from "preact";
import { useState } from "preact/hooks";
import { type Answer, saveSettings } from "../data";
import { Field, FormDialog } from "../ui/Dialog";
import { Loaded } from "../ui/Loaded";
import type {
  EnginesResponse,
  Routine,
  SettingsResponse,
  WorksiteKey,
  WorksitesResponse,
} from "../wire";
import { AreaFields } from "./AreaFields";
import {
  AREAS,
  type Chosen,
  engineOf,
  giveUp,
  hasOwnModels,
  inWorksite,
  modelsInWords,
} from "./areas";
import { InactiveWorksites, MakeInactive } from "./Inactive";
import { ExportWorksite } from "./Moving";
import { RoutineList } from "./Routines";
import { ChangePlace } from "./WorksitePlace";

export interface NamedWorksite {
  key: WorksiteKey;
  label: string;
}

const NO_COPIES = { folder: null, only: null };

/** Every worksite, also one that only the file names: Hopper may not have it, or not yet. */
export function worksitesOf(
  { worksite_engines, worksite_models, copies, setup }: SettingsResponse,
  known: WorksitesResponse | undefined,
): NamedWorksite[] {
  const named = new Map((known?.worksites ?? []).map(({ key, label }) => [key, label]));
  const inactive = new Set((known?.inactive ?? []).map(({ key }) => key));
  for (const map of [worksite_engines, worksite_models, copies, setup]) {
    for (const key of Object.keys(map)) {
      if (!named.has(key) && !inactive.has(key)) named.set(key, key);
    }
  }
  return [...named].map(([key, label]) => ({ key, label }));
}

/** What each worksite works with. */
export function WorksiteList({
  settings,
  engines,
  worksites,
  known,
  onOpen,
  onRemoveRoutine,
}: {
  settings: SettingsResponse;
  /** Adds the choices once they have answered. Nothing that is set waits for it. */
  engines: Answer<EnginesResponse>;
  worksites: NamedWorksite[];
  /** Those that Hopper has. The others can have no routines. */
  known: WorksitesResponse;
  onOpen: (worksite: NamedWorksite) => void;
  onRemoveRoutine: (routine: Routine) => void;
}) {
  return (
    <section class="settings-group" aria-labelledby="settings-worksites">
      <h2 id="settings-worksites">Worksites</h2>
      {!engines.data && <Loaded answer={engines}>{() => null}</Loaded>}
      {worksites.length === 0 && known.inactive.length === 0 && (
        <p class="quiet">There is no worksite yet.</p>
      )}
      {worksites.map((one) => (
        <section key={one.key} class="settings-worksite" aria-label={one.label}>
          <h3>{one.label}</h3>
          {one.label !== one.key && <p class="quiet">{one.key}</p>}
          <WorksiteFacts settings={settings} worksite={one.key} engines={engines.data} />
          <div class="buttons">
            <button
              type="button"
              class="button small"
              aria-label={`Setup: ${one.label}`}
              disabled={settings.problem !== null}
              onClick={() => onOpen(one)}
            >
              Setup
            </button>
            {known.worksites.some(({ key }) => key === one.key) && (
              <>
                <ChangePlace worksite={one} />
                <MakeInactive worksite={one} />
                <ExportWorksite worksite={one} />
              </>
            )}
          </div>
          {known.worksites.some(({ key }) => key === one.key) && (
            <RoutineList worksite={one.key} onRemove={onRemoveRoutine} />
          )}
        </section>
      ))}
      <InactiveWorksites worksites={known.inactive} />
    </section>
  );
}

function WorksiteFacts({
  settings,
  worksite,
  engines,
}: {
  settings: SettingsResponse;
  worksite: WorksiteKey;
  engines: EnginesResponse | undefined;
}) {
  const { folder, only } = settings.copies[worksite] ?? NO_COPIES;
  const setup = settings.setup[worksite];
  const facts: [string, ComponentChildren][] = inWorksite(
    settings,
    worksite,
    settings.known_engines[0] ?? "",
    engines?.engines,
  );
  if (folder) facts.push(["Working copies in", <code>{folder}</code>]);
  if (only) facts.push(["They have only", ["the worksite's own folder", ...only].join(", ")]);
  if (setup) facts.push(["Set up with", <code class="command">{setup}</code>]);
  return (
    <dl class="facts">
      {facts.map(([name, value]) => (
        <div key={name}>
          <dt>{name}</dt>
          <dd>{value}</dd>
        </div>
      ))}
    </dl>
  );
}

/** As a field of several lines holds it, so that a command that was not touched compares as the same. */
const asTyped = (command: string) => command.replace(/\r\n?/g, "\n");

/** The commands with this one for the worksite, or with none where it says nothing. */
function withCommand(all: Record<WorksiteKey, string>, key: WorksiteKey, command: string) {
  const { [key]: _, ...others } = all;
  return command.trim() ? { ...others, [key]: command } : others;
}

const readLines = (text: string) =>
  text
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean);

export function WorksiteDialog({
  worksite: { key, label },
  settings: now,
  engines,
  onClose,
  onSaved,
}: {
  worksite: NamedWorksite;
  settings: SettingsResponse;
  engines: Answer<EnginesResponse>;
  onClose: () => void;
  /** With the versions of the file before and after. */
  onSaved: (from: string, to: string) => void;
}) {
  // What the person looks at while they choose. A newer file is seen by opening this again.
  const [settings] = useState(now);
  const [set, setSet] = useState<Chosen>(settings);
  const copies = settings.copies[key] ?? NO_COPIES;
  const [folder, setFolder] = useState(copies.folder ?? "");
  const [some, setSome] = useState(copies.only !== null);
  const [only, setOnly] = useState((copies.only ?? []).join("\n"));
  const saved = asTyped(settings.setup[key] ?? "");
  const [command, setCommand] = useState(saved);

  return (
    <FormDialog
      title={label}
      submit="Save"
      onClose={onClose}
      onSubmit={async () => {
        const version = await saveSettings({
          version: settings.version,
          worksite_engines: set.worksite_engines,
          worksite_models: set.worksite_models,
          copies: {
            ...settings.copies,
            [key]: { folder: folder.trim() || null, only: some ? readLines(only) : null },
          },
          // Named only when it was changed here, so that saving something else leaves every command as it is.
          setup: command === saved ? undefined : withCommand(settings.setup, key, command),
        });
        onSaved(settings.version, version);
      }}
    >
      {!engines.data && <Loaded answer={engines}>{() => null}</Loaded>}
      <WorksiteAreas
        worksite={key}
        set={set}
        names={settings.known_engines}
        engines={engines.data}
        onChange={setSet}
      />
      <Field
        label="Folder for working copies"
        hint="A full path on the machine that Hopper runs on. Empty keeps them with Hopper's own files."
      >
        <input
          value={folder}
          autocomplete="off"
          autocapitalize="off"
          spellcheck={false}
          onInput={(event) => setFolder(event.currentTarget.value)}
        />
      </Field>
      <label class="check">
        <input
          type="checkbox"
          checked={some}
          onChange={(event) => setSome(event.currentTarget.checked)}
        />
        Working copies have only some folders
      </label>
      {some && (
        <Field
          label="Folders besides the worksite's own"
          hint="One on each line, by its path in the repository, such as libs/shared."
        >
          <textarea
            rows={3}
            value={only}
            autocapitalize="off"
            spellcheck={false}
            onInput={(event) => setOnly(event.currentTarget.value)}
          />
        </Field>
      )}
      <Field
        label="Set-up command"
        hint={
          "Runs on the machine that Hopper runs on, as you, with your login shell's variables, in each new " +
          "working copy of this worksite, and in a Foreman's checkout when that is made. /bin/sh runs it at " +
          "the top of the copy or checkout for at most ten minutes. If it fails, a Job does not start; a " +
          "Foreman starts all the same and is told. It also gets HOPPER_COPY (the copy or checkout), " +
          "HOPPER_WORK_DIR (the folder in it that is worked in), HOPPER_MAIN (your own checkout), " +
          "HOPPER_BRANCH and HOPPER_JOB (the Job's branch and name) and HOPPER_FOREMAN (1 for a Foreman). " +
          "What does not apply is empty. Files it leaves that git does not ignore keep a Foreman's checkout " +
          "from being brought up to date. Leave it empty to run nothing."
        }
      >
        <textarea
          rows={2}
          value={command}
          autocomplete="off"
          autocapitalize="off"
          spellcheck={false}
          onInput={(event) => setCommand(event.currentTarget.value)}
        />
      </Field>
      <p class="quiet">
        This counts for new agents, and models the next time an agent starts. A working copy that is
        there stays as it is.
      </p>
    </FormDialog>
  );
}

/** The engine of each area, and its models: as a sentence, or with their pickers where the worksite has its own. */
function WorksiteAreas({
  worksite,
  set,
  names,
  engines,
  onChange,
}: {
  worksite: WorksiteKey;
  set: Chosen;
  names: string[];
  engines: EnginesResponse | undefined;
  onChange: (set: Chosen) => void;
}) {
  const first = names[0] ?? "";
  const [open, setOpen] = useState(() =>
    AREAS.filter((area) => hasOwnModels(set, worksite, area, first)).map(({ name }) => name),
  );
  return (
    <>
      {AREAS.map((area) => (
        <section key={area.name} class="area" aria-label={area.title}>
          <h3>{area.title}</h3>
          <AreaFields
            area={area}
            set={set}
            worksite={worksite}
            names={names}
            engines={engines}
            engineOnly={!open.includes(area.name)}
            onChange={onChange}
          />
          {open.includes(area.name) ? (
            <button
              type="button"
              class="link"
              onClick={() => {
                onChange(giveUp(set, worksite, area, first));
                setOpen((held) => held.filter((name) => name !== area.name));
              }}
            >
              Use the same models as everywhere
            </button>
          ) : (
            <>
              <p>
                Models as everywhere:{" "}
                {modelsInWords(
                  set,
                  worksite,
                  area,
                  engineOf(set, worksite, area.name, first),
                  engines?.engines,
                )}
              </p>
              <button
                type="button"
                class="button small"
                aria-label={`Give it its own models: ${area.title}`}
                onClick={() => setOpen((held) => [...held, area.name])}
              >
                Give it its own models
              </button>
            </>
          )}
        </section>
      ))}
    </>
  );
}
