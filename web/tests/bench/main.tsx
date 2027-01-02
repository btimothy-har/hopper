// Draws the stops of a walkthrough with nothing around them, for the tests and for looking at them.
// `#tidy-cli/2` is the second stop of that sample.
import { render } from "preact";
import { useEffect, useMemo, useState } from "preact/hooks";
import "../../src/styles/index.css";
import "./bench.css";
import { StopView } from "../../src/views/walkthrough/StopView";
import type { Bench } from "./samples";

function Stops() {
  const [hash, setHash] = useState(location.hash);
  const [bench, setBench] = useState<Bench | null>(null);
  const [name = "", at = "1"] = hash.slice(1).split("/");
  useEffect(() => {
    const read = () => setHash(location.hash);
    addEventListener("hashchange", read);
    return () => removeEventListener("hashchange", read);
  }, []);
  useEffect(() => {
    fetch(`/bench/${name}`).then(async (answer) => setBench(await answer.json()));
  }, [name]);
  const source = useMemo(
    () => ({
      addressOf: (file: string) => `/bench/${name}/${file}`,
      code: (path: string) => bench?.code.find((one) => one.path === path),
    }),
    [name, bench],
  );
  const stop = bench?.stops[Number(at) - 1];
  if (!stop) return null;
  return (
    <main class="bench" key={`${name} ${at}`}>
      <nav>
        {bench.stops.map(({ title }, index) => (
          <a key={index} href={`#${name}/${index + 1}`}>
            {index + 1}. {title}
          </a>
        ))}
      </nav>
      <h1>{stop.title}</h1>
      <StopView stop={stop} worksite={null} source={source} />
    </main>
  );
}

const root = document.getElementById("app");
if (root) render(<Stops />, root);
