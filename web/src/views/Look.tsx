import { useState } from "preact/hooks";
import { chooseLook, chosenLook, LOOKS, type LookName } from "../look";

export function Look() {
  return (
    <section class="settings-group" aria-labelledby="settings-look">
      <h2 id="settings-look">Look</h2>
      <p class="quiet">
        Kept in this browser alone, so a phone can differ. A change counts at once.
      </p>
      <Steps name="text" />
      <Steps name="spacing" />
    </section>
  );
}

function Steps({ name }: { name: LookName }) {
  const [chosen, setChosen] = useState(() => chosenLook(name));
  const { label, steps } = LOOKS[name];
  return (
    <fieldset class="look-steps">
      <legend>{label}</legend>
      <div class="chips">
        {Object.entries(steps).map(([step, words]) => (
          <button
            key={step}
            type="button"
            class="chip"
            aria-pressed={step === chosen}
            onClick={() => {
              setChosen(step);
              chooseLook(name, step);
            }}
          >
            {words}
          </button>
        ))}
      </div>
    </fieldset>
  );
}
