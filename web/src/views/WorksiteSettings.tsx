import type { ComponentChildren } from "preact";
import { useState } from "preact/hooks";
import { type Answer, api, saveSettings, worksitesMoved } from "../data";
import { Failure, Field, FormDialog } from "../ui/Dialog";
import { Loaded } from "../ui/Loaded";
import type {
  EnginesResponse,
  FolderLook,
  Routine,
  SettingsResponse,
  WorksiteKey,
  WorksitesResponse,
} from "../wire";
import { whyOf } from "../words";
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
import { SureDialog } from "./WorksitePlace";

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
      {worksites.map((one) => {
        const isKnown = known.worksites.some(({ key }) => key === one.key);
        return (
          <section key={one.key} class="settings-worksite" aria-label={one.label}>
            <h3>{one.label}</h3>
            {one.label !== one.key && <p class="quiet">{one.key}</p>}
            <WorksiteFacts settings={settings} worksite={one.key} engines={engines.data} />
            <div class="buttons">
              <button
                type="button"
                class="button small"
                aria-label={`Edit: ${one.label}`}
                // A name and a folder can be changed while the file is broken. One that only the file names has neither.
                disabled={!isKnown && settings.problem !== null}
                onClick={() => onOpen(one)}
              >
                Edit
              </button>
              {isKnown && (
                <>
                  <MakeInactive worksite={one} />
                  <ExportWorksite worksite={one} />
                </>
              )}
            </div>
            {isKnown && <RoutineList worksite={one.key} onRemove={onRemoveRoutine} />}
          </section>
        );
      })}
      <InactiveWorksites worksites={known.inactive} onOpen={onOpen} />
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
  worksite: now,
  known,
  settings: latest,
  engines,
  onClose,
  onSaved,
}: {
  worksite: NamedWorksite;
  /** As Hopper has it, with a name and a folder to change. Missing until the list of worksites has come. */
  known: NamedWorksite | undefined;
  settings: SettingsResponse;
  engines: Answer<EnginesResponse>;
  onClose: () => void;
  /** With the versions of the file before and after. */
  onSaved: (from: string, to: string) => void;
}) {
  // As it was when this opened: the folder, by which the worksite is named, may change while this is open.
  const [key] = useState(now.key);
  // Once it is known it stays, also while its new folder is not the one that this was opened with.
  const [place, setPlace] = useState(known);
  if (!place && known) setPlace(known);
  const hasPlace = place !== undefined;
  const label = place?.label ?? now.label;
  // What the person looks at while they choose, and after a save from here what that wrote. A newer file is seen by
  // opening this again.
  const [settings, setSettings] = useState(latest);
  const [set, setSet] = useState<Chosen>(settings);
  /** The name as typed, or `null` while nobody has touched it. */
  const [typedName, setName] = useState<string | null>(null);
  const name = typedName ?? label;
  const [typed, setTyped] = useState<string>(key);
  const copies = settings.copies[key] ?? NO_COPIES;
  const [folder, setFolder] = useState(copies.folder ?? "");
  const [some, setSome] = useState(copies.only !== null);
  const [only, setOnly] = useState((copies.only ?? []).join("\n"));
  const saved = asTyped(settings.setup[key] ?? "");
  const [command, setCommand] = useState(saved);
  const [asked, setAsked] = useState<{ folder: WorksiteKey; look: FolderLook } | null>(null);
  /** Why the yes of the second step did not do all of it. */
  const [failure, setFailure] = useState<string | null>(null);

  const wanted = typed.trim();
  const isElsewhere = hasPlace && wanted !== key;
  const isRenamed = hasPlace && name.trim() !== label;

  /** Saves what was changed here, and says whether there was anything. */
  const saveTheSettings = async () => {
    const mine = { folder: folder.trim() || null, only: some ? readLines(only) : null };
    const isSame = (one: unknown, other: unknown) => JSON.stringify(one) === JSON.stringify(other);
    if (
      isSame(set.worksite_engines[key], settings.worksite_engines[key]) &&
      isSame(set.worksite_models[key], settings.worksite_models[key]) &&
      isSame([mine.folder, mine.only], [copies.folder, copies.only]) &&
      command === saved
    ) {
      return false;
    }
    const change = {
      worksite_engines: set.worksite_engines,
      worksite_models: set.worksite_models,
      copies: { ...settings.copies, [key]: mine },
      // Named only when it was changed here, so that saving something else leaves every command as it is.
      setup: command === saved ? undefined : withCommand(settings.setup, key, command),
    };
    const version = await saveSettings({ version: settings.version, ...change });
    onSaved(settings.version, version);
    setSettings({ ...settings, ...change, setup: change.setup ?? settings.setup, version });
    return true;
  };

  /**
   * The settings go first, and the folder with the name after them: a change of folder takes what is saved for the old
   * one along to the new one. The other way round, these settings would be written for a folder that is no worksite any
   * more.
   */
  const save = async (move: { folder: WorksiteKey; sure: boolean } | null) => {
    const wrote = await saveTheSettings();
    if (!move && !isRenamed) return;
    try {
      if (move) {
        const label = isRenamed ? name.trim() : null;
        await api.changeFolder({ worksite: key, label, ...move });
      } else {
        await api.renameWorksite({ worksite: key, label: name.trim() });
      }
    } catch (error) {
      if (!wrote) throw error;
      let not = "The name is";
      if (move) not = isRenamed ? "The folder and the name are" : "The folder is";
      throw new Error(`The settings are saved. ${not} not: ${whyOf(error)}`);
    } finally {
      // Also after a failure: an answer can get lost although it is done.
      worksitesMoved();
    }
  };

  return (
    <>
      <FormDialog
        title={`Edit ${label}`}
        submit={isElsewhere ? "Next" : "Save"}
        onClose={onClose}
        onSubmit={async () => {
          setFailure(null);
          if (!isElsewhere) return save(null);
          const look = await api.lookAtFolder({ worksite: key, folder: wanted });
          setAsked({ folder: wanted, look });
          return false;
        }}
      >
        {hasPlace && (
          <>
            <Field label="Name" hint="The folder's own name when left empty.">
              <input
                value={name}
                autocomplete="off"
                onInput={(event) => setName(event.currentTarget.value)}
              />
            </Field>
            <Field
              label="Folder"
              hint={
                "The full path on the machine that Hopper runs on. Change it after you moved or renamed the " +
                "repository there. Hopper moves no folder itself."
              }
            >
              <input
                required
                value={typed}
                autocomplete="off"
                autocapitalize="off"
                spellcheck={false}
                onInput={(event) => setTyped(event.currentTarget.value)}
              />
            </Field>
            {isElsewhere && (
              <p class="quiet">
                Next, you see what this means. Nothing is saved before you say yes.
              </p>
            )}
          </>
        )}
        <fieldset class="bare" disabled={latest.problem !== null}>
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
            This counts for new agents, and models the next time an agent starts. A working copy
            that is there stays as it is.
          </p>
        </fieldset>
        <Failure message={failure} />
      </FormDialog>
      {asked && (
        <SureDialog
          worksite={{ key, label }}
          {...asked}
          onClose={() => setAsked(null)}
          onYes={async (sure) => {
            try {
              await save({ folder: asked.folder, sure });
              onClose();
            } catch (error) {
              // Said in the dialog below, where what was typed still is.
              setFailure(whyOf(error));
            }
          }}
        />
      )}
    </>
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
                Models:{" "}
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
                aria-label={`Configure: ${area.title}`}
                onClick={() => setOpen((held) => [...held, area.name])}
              >
                Configure
              </button>
            </>
          )}
        </section>
      ))}
    </>
  );
}
