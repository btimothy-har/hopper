import { useEffect, useState } from "preact/hooks";
import { checkSignIn, signInWith, takeFailedLink } from "./data";
import { Failure, Field, useSending } from "./ui/Dialog";
import { useTitle } from "./ui/title";

function CodeForm() {
  const [code, setCode] = useState("");
  const { sending, failure, send } = useSending(() => signInWith(code));
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        void send();
      }}
    >
      <Field label="Code">
        <input
          class="code-field"
          inputMode="numeric"
          autoComplete="one-time-code"
          required
          value={code}
          onInput={(event) => setCode(event.currentTarget.value)}
        />
      </Field>
      <Failure message={failure} />
      <button type="submit" class="button strong" disabled={sending}>
        Sign in
      </button>
    </form>
  );
}

export function SignInPage() {
  const [failed] = useState(takeFailedLink);
  const [trouble, setTrouble] = useState<string | null>(null);

  useTitle("Sign in");
  useEffect(() => {
    // The link may have been opened in another tab.
    const look = () => void checkSignIn().catch(() => {});
    window.addEventListener("focus", look);
    return () => window.removeEventListener("focus", look);
  }, []);

  async function check() {
    setTrouble(null);
    try {
      await checkSignIn();
      setTrouble("This browser is not signed in yet.");
    } catch (error) {
      setTrouble((error as Error).message);
    }
  }

  return (
    <main class="gate">
      <h1>Sign in to Hopper</h1>
      {failed && (
        <p class="failure" role="alert">
          That link has been used already or is too old. Get a new one.
        </p>
      )}
      <p>
        On the machine that Hopper runs on, run <code>hopper code</code> and type the six digits
        here. A code works once, for five minutes.
      </p>
      <CodeForm />
      <h2>With a link instead</h2>
      <p>
        <code>hopper web</code> signs in a browser on that machine.{" "}
        <code>hopper link {location.origin}</code> prints a link to open in this browser. A link
        works once, for ten minutes.
      </p>
      <button type="button" class="button" onClick={() => void check()}>
        I have opened the link
      </button>
      {trouble && <p role="status">{trouble}</p>}
    </main>
  );
}
