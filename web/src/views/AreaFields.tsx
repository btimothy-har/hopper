import { Fragment } from "preact";
import { useState } from "preact/hooks";
import { Field } from "../ui/Dialog";
import type {
  EngineChoice,
  EnginesResponse,
  ModelChoice,
  ModelsChoice,
  OfferedModel,
  WorksiteKey,
} from "../wire";
import {
  AREAS,
  type Area,
  type Chosen,
  engineOf,
  fallbackOf,
  inWords,
  isSet,
  lookUp,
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
  engineOnly = false,
  onChange,
}: {
  area: Area;
  set: Chosen;
  /** The worksite that this is for alone, or null for all of them. */
  worksite: WorksiteKey | null;
  /** The engines here, the default first. */
  names: string[];
  /** Adds the choices once they have answered. Nothing that is set waits for it. */
  engines: EnginesResponse | undefined;
  /** Where the models are as everywhere and only the engine is chosen. */
  engineOnly?: boolean;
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

  const setEngine = (choice: string) => {
    if (!worksite) return onChange({ ...set, engines: { ...set.engines, [area.name]: choice } });
    // A worksite has an engine for each role, so what the file leaves out is saved with the rest.
    const has = AREAS.map(({ name: role }) => [role, engineOf(set, worksite, role, first)]);
    const here = { ...(Object.fromEntries(has) as EngineChoice), [area.name]: choice };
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
      return { word, from, under: `${from}: ${word || "engine default"}` };
    }
    return { word, from: part?.same ?? "Engine default" };
  };

  const picker = (
    role: Role,
    field: keyof ModelChoice,
    { part, label }: { part?: Part | undefined; label?: string },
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
    // The line under a picker is in sight on a phone, which cuts the words in the picker, and on every screen for a
    // level that takes Default's. A screen reader has them from the picker. A model is named there whole, since two can
    // share their first word.
    const usual = !value && under !== undefined;
    let line: string | null = null;
    if (value) {
      if (field === "model") line = inWords(engine, { ...UNSET, model: value });
    } else if (worksite || word || under) {
      line = under ?? (field === "model" && word ? `${from}: ${word}` : from);
    }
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
        {line && (
          <span class={`field-hint area-from${usual ? " area-usual" : ""}`} aria-hidden="true">
            {line}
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

  const engineField = (
    <EngineField label="Engine" value={name} names={names} engines={engines} onChange={setEngine} />
  );
  const troubles = (
    <>
      {engine?.problem && <p class="failure">Not ready: {engine.problem}</p>}
      {offers?.models_problem && <p class="failure">{offers.models_problem}</p>}
    </>
  );
  if (engineOnly) {
    return (
      <>
        <div class="area-fields">{engineField}</div>
        {troubles}
      </>
    );
  }
  const hasLevels = area.rows.length > 1;
  const parts = partsOf(set, worksite, area, first);
  const isOpen = ({ role }: Part) => isSet(mine[role]) || opened.includes(role);
  const closed = parts.filter((part) => !isOpen(part));
  const shares = sharesSubagents(set, worksite, first);
  return (
    <>
      <div class="area-fields">
        {engineField}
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
                <span class="field-label levels-field" aria-hidden="true">
                  Model
                </span>
                {picker(role, "model", { label: `${level} model` })}
              </span>
              <span class="field">
                <span class="field-label levels-field" aria-hidden="true">
                  Effort
                </span>
                {picker(role, "effort", { label: `${level} effort` }) ?? none}
              </span>
            </Fragment>
          ))}
        </div>
      )}
      {troubles}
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
