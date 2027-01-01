import type {
  EngineChoice,
  EngineState,
  ModelChoice,
  ModelsChoice,
  OpenSettings,
  WorksiteKey,
} from "../wire";

// What each kind of agent works with, and where that comes from. The server looks in the same order.

export type Role = keyof ModelsChoice;
export type AreaName = keyof EngineChoice;
/** The settings that say who works with what. */
export type Chosen = Pick<
  OpenSettings,
  "engines" | "models" | "worksite_engines" | "worksite_models"
>;

/** Something in an area that has a model of its own only when somebody wants that. */
export interface Part {
  role: Role;
  name: string;
  /** What it works with otherwise. */
  same: string;
}

/** One kind of agent. All that is in it works on one engine. */
export interface Area {
  name: AreaName;
  title: string;
  lead: string;
  /** What always has a model and an effort to choose. */
  rows: { role: Role; name: string }[];
  parts: Part[];
}

const SUBAGENTS: Part = { role: "subagents", name: "Subagents", same: "Chosen by the agent" };

export const AREAS: Area[] = [
  {
    name: "foreman",
    title: "Foreman",
    lead: "Talks with you, and hands out the tickets.",
    rows: [{ role: "foreman", name: "Foreman" }],
    parts: [{ role: "summary", name: "Channel summaries", same: "Same as the Foreman" }, SUBAGENTS],
  },
  {
    name: "operator",
    title: "Jobs",
    lead: "Do the work on the tickets. The Foreman gives each Job a level: high for hard work, low for light work, and default for the rest.",
    rows: [
      { role: "job_high", name: "High" },
      { role: "job_default", name: "Default" },
      { role: "job_low", name: "Low" },
    ],
    parts: [SUBAGENTS],
  },
  {
    name: "checker",
    title: "Checker",
    lead: "Checks what a Job did.",
    rows: [{ role: "checker", name: "Checker" }],
    parts: [],
  },
];

export const UNSET: ModelChoice = { model: null, effort: null };
export const NOTHING: ModelsChoice = {
  foreman: UNSET,
  job_high: UNSET,
  job_default: UNSET,
  job_low: UNSET,
  checker: UNSET,
  summary: UNSET,
  subagents: UNSET,
};
export const NOBODY: EngineChoice = { foreman: null, operator: null, checker: null };
const ROLES = Object.keys(NOTHING) as Role[];

export const isSet = ({ model, effort }: ModelChoice) => model !== null || effort !== null;

/** The engine that works in an area. `first` is the default, where the file says nothing. */
export const engineOf = (
  set: Chosen,
  worksite: WorksiteKey | null,
  area: AreaName,
  first: string,
): string => (worksite && set.worksite_engines[worksite]?.[area]) || set.engines[area] || first;

/** Whose choice a role takes where it has none of its own. */
export const fallbackOf = (role: Role): Role | null => {
  if (role === "job_high" || role === "job_low") return "job_default";
  return role === "summary" ? "foreman" : null;
};

/** What a role gets on an engine: what the worksite has, then what is set for all, then the same for its fallback. */
export function lookUp(
  set: Chosen,
  worksite: WorksiteKey | null,
  engine: string,
  role: Role,
): ModelChoice {
  const here = (worksite && set.worksite_models[worksite]?.[engine]) || NOTHING;
  const all = set.models[engine] ?? NOTHING;
  const next = fallbackOf(role);
  const rest = next ? lookUp(set, worksite, engine, next) : UNSET;
  return {
    model: here[role].model ?? all[role].model ?? rest.model,
    effort: here[role].effort ?? all[role].effort ?? rest.effort,
  };
}

/** Subagents have one model for each engine. Where the Foreman and the Jobs share one, it stands with the Jobs. */
export const sharesSubagents = (set: Chosen, worksite: WorksiteKey | null, first: string) =>
  engineOf(set, worksite, "foreman", first) === engineOf(set, worksite, "operator", first);

export function partsOf(
  set: Chosen,
  worksite: WorksiteKey | null,
  area: Area,
  first: string,
): Part[] {
  const elsewhere = area.name === "foreman" && sharesSubagents(set, worksite, first);
  return area.parts.filter((part) => !(elsewhere && part === SUBAGENTS));
}

/** Whether a worksite has models of its own in an area. */
export function hasOwnModels(
  set: Chosen,
  worksite: WorksiteKey,
  area: Area,
  first: string,
): boolean {
  const here = set.worksite_models[worksite]?.[engineOf(set, worksite, area.name, first)];
  const all = [...area.rows, ...partsOf(set, worksite, area, first)];
  return !!here && all.some(({ role }) => isSet(here[role]));
}

/** Whether a worksite works otherwise in an area than what is set for all. */
export const isApart = (set: Chosen, worksite: WorksiteKey, area: Area, first: string) =>
  engineOf(set, worksite, area.name, first) !== engineOf(set, null, area.name, first) ||
  hasOwnModels(set, worksite, area, first);

/** Takes away the models that a worksite has of its own in an area, on every engine. Its engines stay. */
export function giveUp(set: Chosen, worksite: WorksiteKey, area: Area, first: string): Chosen {
  const all = [...area.rows, ...partsOf(set, worksite, area, first)];
  const none = Object.fromEntries(all.map(({ role }) => [role, UNSET]));
  // The Foreman's subagents and those of the Jobs have one role, each on the engine of their area.
  const here = engineOf(set, worksite, area.name, first);
  const others = AREAS.filter(({ name, parts }) => name !== area.name && parts.includes(SUBAGENTS))
    .map(({ name }) => engineOf(set, worksite, name, first))
    .filter((engine) => engine !== here);
  const models = Object.entries(set.worksite_models[worksite] ?? {});
  const left = models.map(([engine, choice]) => {
    const kept = others.includes(engine) ? { subagents: choice.subagents } : {};
    return [engine, { ...choice, ...none, ...kept }];
  });
  return {
    ...set,
    worksite_models: { ...set.worksite_models, [worksite]: Object.fromEntries(left) },
  };
}

export const sameEngines = (one: EngineChoice, other: EngineChoice) =>
  AREAS.every(({ name }) => one[name] === other[name]);

export function sameModels(one: OpenSettings["models"], other: OpenSettings["models"]): boolean {
  const engines = new Set([...Object.keys(one), ...Object.keys(other)]);
  return [...engines].every((engine) => {
    const [a, b] = [one[engine] ?? NOTHING, other[engine] ?? NOTHING];
    return ROLES.every(
      (role) => a[role].model === b[role].model && a[role].effort === b[role].effort,
    );
  });
}

/** A choice in words, such as "Large, high effort". */
export function inWords(engine: EngineState | undefined, { model, effort }: ModelChoice): string {
  const label = engine?.offers?.models.find(({ name }) => name === model)?.label ?? model;
  return [label, effort && `${effort} effort`].filter(Boolean).join(", ");
}

/** The models of an area on an engine, such as "Large, high effort", by level where there are several. */
export function modelsInWords(
  set: Chosen,
  worksite: WorksiteKey | null,
  area: Area,
  name: string,
  engines: EngineState[] | undefined,
): string {
  const engine = engines?.find((one) => one.name === name);
  const said = area.rows.map((row) => {
    const words = inWords(engine, lookUp(set, worksite, name, row.role)) || `as set in ${name}`;
    return area.rows.length > 1 ? `${row.name}: ${words}` : words;
  });
  return said.join(". ");
}

/** All that an area comes to, such as "omega. Large, high effort". */
export function areaInWords(
  set: Chosen,
  worksite: WorksiteKey | null,
  area: Area,
  first: string,
  engines: EngineState[] | undefined,
): string {
  const name = engineOf(set, worksite, area.name, first);
  return `${name}. ${modelsInWords(set, worksite, area, name, engines)}`;
}

/** What a worksite has for an engine that does not do that there, by engine. It counts once somebody chooses that one. */
function keptInWords(set: Chosen, worksite: WorksiteKey, first: string): [string, string][] {
  return Object.entries(set.worksite_models[worksite] ?? {}).flatMap(([name, choice]) => {
    const works = (area: Area) => engineOf(set, worksite, area.name, first) === name;
    const used = AREAS.filter(works).flatMap(({ rows, parts }) => [...rows, ...parts]);
    const said = AREAS.flatMap((area) => [
      ...area.rows.map((row) => ({
        role: row.role,
        name: area.rows.length > 1 ? `${area.title} ${row.name.toLowerCase()}` : area.title,
      })),
      ...area.parts,
    ])
      .filter(({ role }, at, all) => all.findIndex((one) => one.role === role) === at)
      .filter(({ role }) => isSet(choice[role]) && !used.some((one) => one.role === role))
      .map(({ role, name }) => `${name}: ${inWords(undefined, choice[role])}`);
    return said.length > 0 ? [[`Kept for ${name}`, said.join(". ")] as [string, string]] : [];
  });
}

/**
 * What a worksite works with, each with its name and in words: its engines, and then the models that it has of its own,
 * by area and by part. All that the file says is in it, whether the engines have answered or not. They only add what a
 * model is called.
 */
export function inWorksite(
  set: Chosen,
  worksite: WorksiteKey,
  first: string,
  engines: EngineState[] | undefined,
): [string, string][] {
  const names = AREAS.map((area) => engineOf(set, worksite, area.name, first));
  // One that every role has is said once.
  const works: [string, string] = names.every((name) => name === names[0])
    ? ["Engine", names[0] ?? first]
    : ["Engines", AREAS.map((area, n) => `${area.title} ${names[n]}`).join(", ")];
  const own: [string, string][] = AREAS.filter((area) =>
    hasOwnModels(set, worksite, area, first),
  ).flatMap((area) => {
    const name = engineOf(set, worksite, area.name, first);
    const engine = engines?.find((one) => one.name === name);
    const here = set.worksite_models[worksite]?.[name] ?? NOTHING;
    const parts = partsOf(set, worksite, area, first).filter(({ role }) => isSet(here[role]));
    return [
      [area.title, modelsInWords(set, worksite, area, name, engines)],
      ...parts.map((part): [string, string] => [
        `${part.name} of ${area.name === "foreman" ? "the Foreman" : "Jobs"}`,
        inWords(engine, lookUp(set, worksite, name, part.role)),
      ]),
    ];
  });
  return [works, ...own, ...keptInWords(set, worksite, first)];
}
