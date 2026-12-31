// Gives subagents the model and the effort that the person set for them. With no effort set, Hopper's own subagent gets
// its parent's. Loaded in a session and in a check alike. omp loads this file as it is.

interface Spawn {
  /** The name of the subagent's definition. */
  agent: string;
  /** The models omp would try, in this order, each with its effort behind a colon or without one. */
  patterns: string[];
}

interface Omp {
  /** How hard the agent that spawns thinks now. Nothing for a model that does not think. */
  getThinkingLevel(): string | undefined;
  on(event: "before_subagent_spawn", run: (event: Spawn) => { model: string[] } | undefined): void;
}

const model = process.env.HOPPER_SUBAGENT_MODEL;
const effort = process.env.HOPPER_SUBAGENT_EFFORT;
const EFFORTS = (process.env.HOPPER_EFFORTS ?? "").split(",");

/** A model's name may have a colon of its own. */
function withoutEffort(pattern: string): string {
  const at = pattern.lastIndexOf(":");
  return at > 0 && EFFORTS.includes(pattern.slice(at + 1)) ? pattern.slice(0, at) : pattern;
}

/** A pattern that names an effort keeps it: the person put it there. */
function withDefault(pattern: string, level: string): string {
  return withoutEffort(pattern) === pattern ? `${pattern}:${level}` : pattern;
}

export default function subagents(omp: Omp): void {
  omp.on("before_subagent_spawn", (event) => {
    const models = model ? [model] : event.patterns;
    if (models.length === 0) return undefined;
    if (effort) return { model: models.map((one) => `${withoutEffort(one)}:${effort}`) };
    // Its definition names no effort, and omp would give it the person's default, however hard its parent thinks.
    const level = event.agent === "devils-advocate" ? omp.getThinkingLevel() : undefined;
    if (level) return { model: models.map((one) => withDefault(one, level)) };
    return model ? { model: models } : undefined;
  });
}
