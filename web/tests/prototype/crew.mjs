// Plays the Foremen of the sample data: they come online, read what was written to them, and answer.
const STEP = 500;
const START = 2000;
/** What the page of a walkthrough says in the channel. Its notes are answered where they stand. */
const FROM_A_WALK = /^(Go: |\d+ notes? on )/;
const TURN = 2500;
const ANSWER = "I have read this. I am only played here, so I say the same to everything.";

export function playForemen(workspace) {
  const reading = new Map();

  const unread = (agent) =>
    workspace.conversations
      .filter((one) => one.worksite === agent.worksite && "channel" in one.about)
      .map((one) => {
        const answered = one.posts.findLastIndex((post) => post.author.kind === "foreman");
        const posts = one.posts.slice(answered + 1).filter((post) => {
          if (post.author.kind !== "human") return false;
          return post.receipts.every((receipt) => receipt.progress === "posted");
        });
        return { id: one.id, posts };
      })
      .filter((one) => one.posts.length > 0);

  const step = () => {
    const now = Date.now();
    for (const { agent } of workspace.agents) {
      const { person, state, since } = agent;
      if (person.kind !== "foreman") continue;
      const id = person.agent_id;
      if (state === "starting" && now - since > START) workspace.setState(id, { state: "idle" });
      if (state === "idle") {
        const found = unread(agent);
        if (found.length === 0) continue;
        for (const { id: conversation, posts } of found) {
          for (const post of posts) {
            // One that came online later was not there when it was written.
            post.receipts = [{ agent: person, progress: "posted" }];
            workspace.take(conversation, post.id, person);
          }
        }
        const asked = found.filter(({ posts }) => !FROM_A_WALK.test(posts.at(-1).text));
        if (asked.length === 0) continue;
        reading.set(id, asked);
        workspace.setState(id, { state: "working" });
      }
      if (state === "working" && reading.has(id) && now - since > TURN) {
        for (const { id: conversation, posts } of reading.get(id)) {
          workspace.take(conversation, posts.at(-1).id, person, ANSWER);
        }
        reading.delete(id);
        workspace.setState(id, { state: "idle" });
      }
    }
  };
  setInterval(step, STEP);
}
