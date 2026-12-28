// The notes of a release. `node scripts/release-notes.mjs <version>` prints what the draft of that version gets, which
// is docs/releases/<version>.md as it is, and fails when a release cannot go out with it. A folder after the version is
// the repository.

import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

/** What every release has to say: how to install it and how to check a download. */
const HEADING = "## Install or upgrade";

/** The notes of a version, byte for byte. Throws words that say what to do. */
export function notes(root, version) {
  if (!/^\d+\.\d+\.\d+$/.test(version)) {
    throw new Error("name a version as three numbers, such as 1.2.3, without the v of its tag");
  }
  const file = `docs/releases/${version}.md`;
  const fix = "Write it as references/releasing.md says under \"The notes\", and commit it before the tag.";
  let text;
  try {
    text = readFileSync(join(root, file));
  } catch (error) {
    if (error.code !== "ENOENT") throw error;
    throw new Error(`${file} is not there, so ${version} has no release notes. ${fix}`);
  }
  if (!text.toString().split(/\r?\n/).includes(HEADING)) {
    throw new Error(`${file} has no heading "${HEADING}", so it does not say how to install the release. ${fix}`);
  }
  return text;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [version = "", root = join(import.meta.dirname, "..")] = process.argv.slice(2);
  try {
    process.stdout.write(notes(root, version));
  } catch (error) {
    console.error(`release notes: ${error.message}`);
    process.exitCode = 1;
  }
}
