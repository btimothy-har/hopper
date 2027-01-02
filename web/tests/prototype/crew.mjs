// Plays the Foremen of the sample data: they come online, read what was written to them, and answer.
const STEP = 500;
const START = 2000;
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

  /** The Operators answer the comments on their walkthroughs. */
  const answerComments = (now) => {
    const { walkthroughs } = workspace;
    for (const { worksite, number, comment, author } of walkthroughs.unanswered()) {
      if (now - comment.sent_at < TURN) continue;
      const { place } = comment;
      const about = place.on === "comment" ? place : { on: "comment", number: comment.number };
      walkthroughs.say(worksite, number, author, about, ANSWER);
    }
  };

  const step = () => {
    const now = Date.now();
    answerComments(now);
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
        reading.set(id, found);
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
