import { queries, removeRoutine, switchRoutine, useQuery } from "../data";
import { Failure, FormDialog, useSending } from "../ui/Dialog";
import { Loaded } from "../ui/Loaded";
import type { Agent, Routine, WorksiteKey } from "../wire";
import { leadsFloor, routineDays, routinePaused, routineRan } from "../words";

/** What the Foreman of a worksite does at a set time. A worksite without any shows nothing. */
export function RoutineList({
  worksite,
  onRemove,
}: {
  worksite: WorksiteKey;
  onRemove: (routine: Routine) => void;
}) {
  const routines = useQuery(queries.routines(worksite));
  const has = !!routines.data?.routines.length;
  const agents = useQuery(has ? queries.agents({ worksite }) : null);
  if (!has && !routines.error) return null;
  return (
    <div class="routines">
      <h4>Routines</h4>
      <Loaded answer={routines}>
        {({ routines }) => (
          <ul>
            {routines.map((routine) => (
              <RoutineItem
                key={routine.id}
                routine={routine}
                // Not known yet is not the same as none.
                foreman={agents.data && (agents.data.agents.find(leadsFloor) ?? null)}
                onRemove={() => onRemove(routine)}
              />
            ))}
          </ul>
        )}
      </Loaded>
    </div>
  );
}

function RoutineItem({
  routine,
  foreman,
  onRemove,
}: {
  routine: Routine;
  foreman: Agent | null | undefined;
  onRemove: () => void;
}) {
  const { name, words, days, time, zone, channel } = routine;
  const on = routine.next_at !== null;
  const { sending, failure, send } = useSending(() => switchRoutine(routine, !on));
  const shown = sending ? !on : on;
  const paused = routinePaused(routine, foreman);
  return (
    <li aria-label={name}>
      <div class="routine-head">
        <strong>{name}</strong>
        <label>
          <input
            type="checkbox"
            role="switch"
            aria-label={`${name} is on`}
            // Not disabled meanwhile, since that would take the focus away from it.
            aria-busy={sending}
            aria-checked={shown}
            checked={shown}
            onChange={() => void send()}
          />{" "}
          On
        </label>
      </div>
      <p class="routine-words">{words}</p>
      <p class="quiet">
        {routineDays(days)} at {time} ({zone}), in #{channel}
      </p>
      <p class="quiet">{routineRan(routine, Date.now())}</p>
      {paused && <p class="routine-paused">{paused}</p>}
      <Failure message={failure} />
      <button type="button" class="link" aria-label={`Take away ${name}`} onClick={onRemove}>
        Take away
      </button>
    </li>
  );
}

export function RemoveRoutineDialog({
  routine,
  onClose,
}: {
  routine: Routine;
  onClose: () => void;
}) {
  return (
    <FormDialog
      title={`Take away ${routine.name}?`}
      submit="Take away"
      onClose={onClose}
      onSubmit={() => removeRoutine(routine)}
    >
      <p>
        The Foreman no longer does this. To have it back, ask for it again. To pause it, switch it
        off.
      </p>
    </FormDialog>
  );
}
