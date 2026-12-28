import type { Answer } from "../data";
import { Field } from "../ui/Dialog";
import { Loaded } from "../ui/Loaded";
import type { EnginesResponse } from "../wire";

/** Which engine works in a role. */
export function EngineField({
  label,
  unset,
  value,
  names,
  engines,
  onChange,
}: {
  label: string;
  /** What it means to choose none, or null where one is always chosen. */
  unset: string | null;
  value: string | null;
  /** The engines here by name, and what they said once they have answered. */
  names: string[];
  engines: EnginesResponse | undefined;
  onChange: (engine: string | null) => void;
}) {
  const isReady = (name: string) => !engines?.engines.find((one) => one.name === name)?.problem;
  return (
    <Field label={label}>
      <select value={value ?? ""} onChange={(event) => onChange(event.currentTarget.value || null)}>
        {unset !== null && <option value="">{unset}</option>}
        {value && !names.includes(value) && (
          <option value={value}>{`${value} (not in this Hopper)`}</option>
        )}
        {names.map((name) => (
          <option key={name} value={name}>
            {isReady(name) ? name : `${name} (not ready)`}
          </option>
        ))}
      </select>
    </Field>
  );
}

/** What this Hopper can work with. Asking the engines takes a moment, so the rest of the page does not wait. */
export function EngineList({ engines }: { engines: Answer<EnginesResponse> }) {
  return (
    <section class="settings-group" aria-label="Engines here">
      <Loaded answer={engines}>
        {(held) => (
          <ul class="engines">
            {held.engines.map(({ name, version, problem }) => (
              <li key={name}>
                <strong>{name}</strong>{" "}
                {problem ? <span class="failure">Not ready: {problem}</span> : `Ready, ${version}`}
              </li>
            ))}
          </ul>
        )}
      </Loaded>
      {engines.data && (
        <button type="button" class="button small" onClick={engines.retry}>
          Look again
        </button>
      )}
    </section>
  );
}
