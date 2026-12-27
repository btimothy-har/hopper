import { Fragment } from "preact";
import { useState } from "preact/hooks";
import { Field } from "../ui/Dialog";
import type {
  EnginesResponse,
  ModelChoice,
  ModelsChoice,
  OfferedModel,
  WorksiteKey,
} from "../wire";
import {
  type Area,
  type Chosen,
  engineOf,
  fallbackOf,
  inWords,
  isSet,
  lookUp,
  NOBODY,
  NOTHING,
  type Part,
  partsOf,
  type Role,
  sharesSubagents,
  UNSET,
} from "./areas";
import { EngineField } from "./Engines";

/** The engine of one area, with the models of that engine beside it. */
export function AreaFields({
  area,
  set,
  worksite,
  names,
  engines,
  onChange,
}: {
  area: Area;
  set: Chosen;
  /** The worksite that this is for alone, or null for all of them. */
  worksite: WorksiteKey | null;
  /** The engines here. The first does what nobody set. */
  names: string[];
  /** Adds the choices once they have answered. Nothing that is set waits for it. */
  engines: EnginesResponse | undefined;
  onChange: (set: Chosen) => void;
}) {
  const [opened, setOpened] = useState<Role[]>([]);
  const first = names[0] ?? "";
  const name = engineOf(set, worksite, area.name, first);
  const everywhere = engineOf(set, null, area.name, first);
  const engine = engines?.engines.find((one) => one.name === name);
  const offers = engine?.offers;
  const all = set.models[name] ?? NOTHING;
  const mine = worksite ? (set.worksite_models[worksite]?.[name] ?? NOTHING) : all;

  const setEngine = (choice: string | null) => {
    if (!worksite) return onChange({ ...set, engines: { ...set.engines, [area.name]: choice } });
    const here = { ...(set.worksite_engines[worksite] ?? NOBODY), [area.name]: choice };
    onChange({ ...set, worksite_engines: { ...set.worksite_engines, [worksite]: here } });
  };
  const setModel = (role: Role, choice: ModelChoice) => {
    const models: ModelsChoice = { ...mine, [role]: choice };
    if (!worksite) return onChange({ ...set, models: { ...set.models, [name]: models } });
    const here = { ...set.worksite_models[worksite], [name]: models };
    onChange({ ...set, worksite_models: { ...set.worksite_models, [worksite]: here } });
  };

  /** What holds once a picker is empty, and where that comes from. */
  const inherited = (role: Role, field: keyof ModelChoice, part: Part | undefined) => {
    const other = fallbackOf(role);
    const next = other ? lookUp(set, worksite, name, other) : UNSET;
    const value = (worksite ? all[role][field] : null) ?? next[field];
    const word = field === "model" ? inWords(engine, { ...UNSET, model: value }) : (value ?? "");
    if (worksite && all[role][field] !== null) {
      return { word, from: name === everywhere ? "As everywhere" : `As set for ${name}` };
    }
    // A level says whose it takes also when that is nothing but what the engine is set to. A picker may cut its words,
    // so the line under it names what that is.
    if (other === "job_default") {
      const from = "Same as Default";
      const under = `${from}: ${word || `as set in ${name}`}`;
      return { word: word || `As set in ${name}`, from, under };
    }
    return { word, from: part?.same ?? `As set in ${name}` };
  };

  const picker = (
    role: Role,
    field: keyof ModelChoice,
    { part, label, level }: { part?: Part | undefined; label?: string; level?: boolean },
  ) => {
    const value = mine[role][field];
    const { word, from, under } = inherited(role, field, part);
    const works = lookUp(set, worksite, name, role).model;
    const known = offers?.models ?? [];
    const efforts = known.find((one) => one.name === works)?.efforts ?? offers?.efforts ?? [];
    if (engines && field === "effort" && efforts.length === 0 && !value) return null;
    const isListed =
      field === "model" ? known.some((one) => one.name === value) : efforts.includes(value ?? "");
    const missing = field === "model" ? "not in the list" : "not for this model";
    return (
      <>
        <select
          aria-label={label}
          value={value ?? ""}
          onChange={(event) =>
            setModel(role, { ...mine[role], [field]: event.currentTarget.value || null })
          }
        >
          <option value="">
            {word ? `${word} (${from.charAt(0).toLowerCase()}${from.slice(1)})` : from}
          </option>
          {value && !isListed && (
            <option value={value}>{offers ? `${value} (${missing})` : value}</option>
          )}
          {field === "model" ? (
            <ModelOptions models={known} />
          ) : (
            efforts.map((effort) => (
              <option key={effort} value={effort}>
                {effort}
              </option>
            ))
          )}
        </select>
        {/* In sight on a phone, which cuts the words in the picker, and on every screen for a level that takes Default's.
            A screen reader has them from the picker. */}
        {!value && (worksite || word) && (
          <span class={`field-hint area-from${under ? " area-usual" : ""}`} aria-hidden="true">
            {under ?? from}
          </span>
        )}
        {/* A level's own model, whole, since the picker cuts it on a phone. Two models can share their first word. */}
        {level && field === "model" && value && (
          <span class="field-hint area-from" aria-hidden="true">
            {inWords(engine, { ...UNSET, model: value })}
          </span>
        )}
      </>
    );
  };
  const none = <p class="quiet area-none">No effort to set</p>;

  const pair = (role: Role, part?: Part) => {
    const can = (allowed: boolean | undefined) => role !== "subagents" || allowed !== false;
    const effort = picker(role, "effort", { part });
    return (
      <>
        {can(offers?.subagent_model) && (
          <Field label="Model">{picker(role, "model", { part })}</Field>
        )}
        {can(offers?.subagent_effort) && (effort ? <Field label="Effort">{effort}</Field> : none)}
      </>
    );
  };

  // The engine that works while none is set is shown by its name, so there is no more to choose then.
  const isNamed = set.engines[area.name] !== null;
  const noEngine = worksite ? `As everywhere: ${everywhere}` : isNamed ? `Not set: ${first}` : null;
  const hasLevels = area.rows.length > 1;
  const parts = partsOf(set, worksite, area, first);
  const isOpen = ({ role }: Part) => isSet(mine[role]) || opened.includes(role);
  const closed = parts.filter((part) => !isOpen(part));
  const shares = sharesSubagents(set, worksite, first);
  return (
    <>
      <div class="area-fields">
        <EngineField
          label="Engine"
          unset={noEngine}
          value={worksite ? (set.worksite_engines[worksite]?.[area.name] ?? null) : name}
          names={names}
          engines={engines}
          onChange={setEngine}
        />
        {!hasLevels && area.rows.map(({ role }) => <Fragment key={role}>{pair(role)}</Fragment>)}
      </div>
      {hasLevels && (
        <div class="levels">
          <span class="field-label">Level</span>
          <span class="field-label">Model</span>
          <span class="field-label">Effort</span>
          {area.rows.map(({ role, name: level }) => (
            <Fragment key={role}>
              <span class="levels-name">{level}</span>
              <span class="field">
                {picker(role, "model", { label: `${level} model`, level: true })}
              </span>
              <span class="field">
                {picker(role, "effort", { label: `${level} effort` }) ?? none}
              </span>
            </Fragment>
          ))}
        </div>
      )}
      {engine?.problem && <p class="failure">Not ready: {engine.problem}</p>}
      {offers?.models_problem && <p class="failure">{offers.models_problem}</p>}
      {parts.filter(isOpen).map((part) => (
        <fieldset key={part.role} class="area-part">
          <legend>{part.name}</legend>
          <div class="area-fields">
            {pair(part.role, part)}
            <button
              type="button"
              class="link"
              onClick={() => {
                setOpened((held) => held.filter((role) => role !== part.role));
                setModel(part.role, UNSET);
              }}
            >
              {worksite && isSet(all[part.role]) ? "As everywhere" : part.same}
            </button>
          </div>
          {part.role === "subagents" && area.name === "operator" && shares && (
            <p class="quiet">The Foreman's subagents use this too, since both work with {name}.</p>
          )}
        </fieldset>
      ))}
      {worksite &&
        closed
          .filter(({ role }) => isSet(all[role]))
          .map(({ role, name: who }) => (
            <p key={role} class="quiet">
              {who}, as everywhere: {inWords(engine, all[role])}.
            </p>
          ))}
      {closed.length > 0 && (
        <p class="area-more">
          <span class="quiet">Use another model for:</span>
          {closed.map(({ role, name: who }) => (
            <button
              key={role}
              type="button"
              class="chip"
              onClick={() => setOpened((held) => [...held, role])}
            >
              {who}
            </button>
          ))}
        </p>
      )}
      {area.name === "foreman" && shares && isSet(lookUp(set, worksite, name, "subagents")) && (
        <p class="quiet">Its subagents use what is set under Jobs, since both work with {name}.</p>
      )}
    </>
  );
}

/** The models under who provides them, in the order of the engine. */
function ModelOptions({ models }: { models: OfferedModel[] }) {
  const groups = new Map<string | null, OfferedModel[]>();
  for (const one of models) groups.set(one.group, [...(groups.get(one.group) ?? []), one]);
  return (
    <>
      {[...groups].map(([group, all]) => {
        const options = all.map(({ name, label }) => (
          <option key={name} value={name}>
            {label}
          </option>
        ));
        return group ? (
          <optgroup key={group} label={group}>
            {options}
          </optgroup>
        ) : (
          options
        );
      })}
    </>
  );
}
