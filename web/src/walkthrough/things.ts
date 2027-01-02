// What a stop of a walkthrough shows. The server has made it tidy: every thing has a kind that is known here, and at
// least one version.

export type ThingKind =
  "code" | "text" | "table" | "chart" | "diagram" | "pictures" | "link" | "page";

export interface Picture {
  file: string;
  /** Its caption. */
  text: string;
}

/** What a thing shows in one of its versions. Which of the contents it has depends on its kind. */
export interface Version {
  /** `Before` and `Now`, or what else tells them apart. Nothing where there is one. */
  name: string;
  /** Written in the walkthrough itself. */
  text?: string;
  /** Or the name of a file that came with it. Of code, its path in the repository. */
  file?: string;
  url?: string;
  steps?: Picture[];
  /** What stands at the place of each letter. */
  points: Record<string, string>;
}

export interface Thing {
  kind: ThingKind;
  name: string;
  /** Where it comes from, in the words of the agent. */
  from: string;
  versions: Version[];
  /** Of code, which part to show: `10-32, 40`. */
  lines?: string;
  /** Of a chart. */
  draw?: "bars" | "lines";
}

export interface Stop {
  title: string;
  words: string;
  show: Thing[];
}
