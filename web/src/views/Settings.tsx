import { useEffect, useState } from "preact/hooks";
import { isLate, queries, saveSettings, useQuery } from "../data";
import { go, hrefTo, type SettingsTab } from "../route";
import { Failure, useSending } from "../ui/Dialog";
import { Loaded } from "../ui/Loaded";
import { Page } from "../ui/Shell";
import type { EditSettings, EnginesResponse, Routine, SettingsResponse } from "../wire";
import { AreaFields } from "./AreaFields";
import { AREAS, type Chosen, isApart, sameEngines, sameModels } from "./areas";
import { EngineList } from "./Engines";
import { Look } from "./Look";
import { Names } from "./Names";
import { RemoveRoutineDialog } from "./Routines";
import {
  NUMBERS,
  type NumberName,
  type Numbers,
  Upkeep,
  type WrongNumber,
  wrongNumber,
} from "./Upkeep";
import { type NamedWorksite, WorksiteDialog, WorksiteList, worksitesOf } from "./WorksiteSettings";

const TABS: [SettingsTab, string][] = [
  ["agents", "Agents"],
  ["worksites", "Worksites"],
  ["look", "Look"],
  ["upkeep", "Upkeep"],
];

/** The form that Save sends from the foot of the page, and Enter in one of its fields. */
const FORM = "settings-form";

/** The settings in tabs. What was changed in one waits there while the person looks at another. */
export function SettingsView({ tab }: { tab: SettingsTab }) {
  const settings = useQuery(queries.settings());
  const engines = useQuery(queries.engines());
  const worksites = useQuery(queries.worksites());
  // The feed does not tell of a change in the file, so what is still held from an earlier visit may be old.
  // biome-ignore lint/correctness/useExhaustiveDependencies: only when the page opens
  useEffect(() => {
    if (settings.data) settings.retry();
    if (engines.data) engines.retry();
  }, []);

  const [worksite, setWorksite] = useState<NamedWorksite | null>(null);
  const [leaving, setLeaving] = useState<Routine | null>(null);
  const [draft, setDraft] = useState<Pick<Chosen, "engines" | "models"> | null>(null);
  const [numbers, setNumbers] = useState<Numbers>({});
  // The file that the first change was made from. What is saved must not hide a newer one.
  const [version, setVersion] = useState<string | null>(null);
  const [wrong, setWrong] = useState<WrongNumber | null>(null);
  const [saved, setSaved] = useState(false);
  /** Whether something was changed since saving failed, so that the reason may no longer hold. */
  const [movedOn, setMovedOn] = useState(false);

  const held = settings.data;
  const newEngines = draft && held && !sameEngines(draft.engines, held.engines);
  const newModels = draft && held && !sameModels(draft.models, held.models);
  const newNumbers = NUMBERS.filter(({ name }) => {
    const text = numbers[name];
    return held && text !== undefined && text !== `${held[name]}`;
  });
  const waiting: Record<SettingsTab, boolean> = {
    agents: !!newEngines || !!newModels,
    worksites: false,
    look: false,
    upkeep: newNumbers.length > 0,
  };
  const changed = TABS.filter(([id]) => waiting[id]).map(([, name]) => name);

  const reset = () => {
    setDraft(null);
    setNumbers({});
    setVersion(null);
    setWrong(null);
    setMovedOn(true);
  };
  const touched = (now: SettingsResponse) => {
    setVersion((from) => from ?? now.version);
    setWrong(null);
    setSaved(false);
    setMovedOn(true);
  };
  const saving = useSending(async () => {
    if (!held) return;
    const change: EditSettings = { version: version ?? held.version };
    if (newEngines) change.engines = draft.engines;
    if (newModels) change.models = draft.models;
    for (const { name } of newNumbers) change[name] = Number(numbers[name]);
    try {
      await saveSettings(change);
    } catch (error) {
      if (isLate(error)) reset();
      setMovedOn(false);
      throw error;
    }
    reset();
    setSaved(true);
  });
  const save = () => {
    // Enter in something that saves by itself, such as a routine's switch, sends the form too.
    if (changed.length === 0) return;
    const found = wrongNumber(numbers);
    setWrong(found);
    if (found) go({ view: "settings", tab: "upkeep" });
    else void saving.send();
  };

  // What waits in the tabs was made from the file that was just replaced. When it was made from an older one, saving
  // it still has to be refused.
  const replaced = (from: string, to: string) => setVersion((mine) => (mine === from ? to : mine));

  const locked = saving.sending || !!held?.problem;
  const failure = wrong?.why ?? (movedOn ? null : saving.failure);
  const foot = (changed.length > 0 || failure || saved) && (
    <div class="settings-foot">
      <Failure message={failure} />
      {changed.length > 0 && (
        <div class="buttons">
          <button type="submit" form={FORM} class="button strong" disabled={locked}>
            Save
          </button>
          <button type="button" class="button" disabled={locked} onClick={reset}>
            Discard
          </button>
          <span class="quiet">Not saved yet: {changed.join(", ")}</span>
        </div>
      )}
      {saved && changed.length === 0 && (
        <p class="quiet" role="status">
          Saved. It counts from now on.
        </p>
      )}
    </div>
  );

  return (
    <Page title="Settings" foot={foot}>
      <nav class="settings-tabs" aria-label="Settings">
        {TABS.map(([id, name]) => (
          <a
            key={id}
            href={hrefTo({ view: "settings", tab: id })}
            aria-current={id === tab ? "page" : undefined}
          >
            {name}
            {waiting[id] && <span class="settings-dot" role="img" aria-label="not saved yet" />}
          </a>
        ))}
      </nav>
      {/* A browser keeps its look by itself, so that waits for no settings. */}
      {tab === "look" && (
        <div class="settings">
          <Look />
        </div>
      )}
      <Loaded answer={settings}>
        {(held) => {
          const all = worksitesOf(held, worksites.data);
          return (
            <form
              id={FORM}
              class="settings"
              hidden={tab === "look"}
              noValidate
              onSubmit={(event) => {
                event.preventDefault();
                save();
              }}
            >
              <Notices settings={held} />
              {tab === "agents" && (
                <>
                  <Agents
                    set={{ ...held, ...draft }}
                    saved={held}
                    names={held.known_engines}
                    engines={engines.data}
                    worksites={all}
                    locked={locked}
                    onOpen={setWorksite}
                    onChange={({ engines, models }) => {
                      touched(held);
                      setDraft({ engines, models });
                    }}
                  />
                  <EngineList engines={engines} />
                </>
              )}
              {tab === "worksites" && (
                <Loaded answer={worksites}>
                  {(known) => (
                    <WorksiteList
                      settings={held}
                      engines={engines}
                      worksites={all}
                      known={known}
                      onOpen={setWorksite}
                      onRemoveRoutine={setLeaving}
                    />
                  )}
                </Loaded>
              )}
              {tab === "upkeep" && (
                <Upkeep
                  settings={held}
                  numbers={numbers}
                  wrong={wrong}
                  locked={locked}
                  onChange={(name: NumberName, text) => {
                    touched(held);
                    setNumbers((all) => ({ ...all, [name]: text }));
                  }}
                />
              )}
            </form>
          );
        }}
      </Loaded>
      {/* Outside the form, since a name counts when it is added and not when the rest is saved. */}
      {tab === "upkeep" && held && <Names settings={held} locked={locked} onSaved={replaced} />}
      {leaving && <RemoveRoutineDialog routine={leaving} onClose={() => setLeaving(null)} />}
      {worksite && held && (
        <WorksiteDialog
          worksite={worksite}
          settings={held}
          engines={engines}
          onClose={() => setWorksite(null)}
          onSaved={replaced}
        />
      )}
    </Page>
  );
}

function Agents({
  set,
  saved,
  names,
  engines,
  worksites,
  locked,
  onOpen,
  onChange,
}: {
  set: Chosen;
  saved: Chosen;
  names: string[];
  /** Adds the choices once they have answered. Nothing that is set waits for it. */
  engines: EnginesResponse | undefined;
  worksites: NamedWorksite[];
  locked: boolean;
  onOpen: (worksite: NamedWorksite) => void;
  onChange: (set: Chosen) => void;
}) {
  const first = names[0] ?? "";
  return (
    <>
      <p class="quiet">
        An engine chosen here is for worksites added from now on. One that is there keeps its own,
        which you change under Worksites. Models and efforts also count for those, where they have
        none of their own.
      </p>
      {AREAS.map((area) => {
        const others = worksites.filter(({ key }) => isApart(saved, key, area, first));
        return (
          <fieldset key={area.name} class="settings-group area" disabled={locked}>
            <legend>{area.title}</legend>
            <p class="quiet">{area.lead}</p>
            <AreaFields
              area={area}
              set={set}
              worksite={null}
              names={names}
              engines={engines}
              onChange={(next) => {
                // Back on the engine that works while none is set is no change.
                const engine = next.engines[area.name];
                const isBack = engine === first && saved.engines[area.name] === null;
                const engines = { ...next.engines, [area.name]: isBack ? null : engine };
                onChange({ ...next, engines });
              }}
            />
            {others.length > 0 && (
              <p>
                Different in{" "}
                {others.map((one, index) => (
                  <span key={one.key}>
                    {index > 0 && ", "}
                    <button type="button" class="link" onClick={() => onOpen(one)}>
                      {one.label}
                    </button>
                  </span>
                ))}
              </p>
            )}
          </fieldset>
        );
      })}
      <p class="quiet">
        A change counts the next time an agent starts or a check runs. An agent that has begun stays
        with its engine.
      </p>
    </>
  );
}

function Notices({ settings }: { settings: SettingsResponse }) {
  const waits = settings.waits_for_restart;
  return (
    <>
      {settings.problem && (
        <div class="failure" role="alert">
          <p>
            The file with the settings cannot be used, so what it said before still holds. Put it
            right on the machine, and then you can change settings here again.
          </p>
          <p>{settings.problem}</p>
        </div>
      )}
      {waits.length > 0 && (
        <p class="settings-note" role="status">
          Restart Hopper for the new <code>{waits.join(" and ")}</code> to count.
        </p>
      )}
    </>
  );
}
