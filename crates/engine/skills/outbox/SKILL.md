---
name: outbox
description: "Use before you file a text in the outbox, where the person approves what goes out in their name, and when one comes back to you: how to write outbox.json, remarks at lines of code, answers to review comments, and what sends a review, a comment or a release"
---

# The outbox

A text waits here until the person has read it. They approve it and it is sent, they send it back with comments, or they say no. The publishing skill says which texts need that.

1. **Write `outbox.json`** into a new folder outside the repository, such as in the temporary folder.
2. **Call `file_outbox_text` once the file is written,** and never together with the call that writes it: the two may run at the same time.
3. **Name it where you tell of the work,** by its number, such as O12. Go on with what does not depend on it, or end your turn: you hear in the ticket what came of it.

It is sent for you after their yes. Never send it yourself, or in another way.

```json
{
  "title": "Review of pull request 63",
  "to": "Tomas Reed",
  "context": "Tomas asked you to review how reminders are sent, and this asks him for one change before he merges.\n\nReminders are now sent by three workers at once. Two of them can take the same one, and then somebody gets it twice. I ran it with three workers: 4 of 200 came twice. The rest of the change is fine.",
  "text": "Thanks, this is a lot easier to follow than what we had. One thing before you merge: two workers can pick up the same reminder.",
  "change": { "from": "5b1e0c7", "to": "9f3a2d4" },
  "remarks": [
    {
      "path": "src/reminders.py",
      "lines": "41-42",
      "text": "Two workers can both read this row before either marks it as sent. Could you take it with `FOR UPDATE SKIP LOCKED`?"
    }
  ],
  "evidence": "Three workers on 200 reminders: 204 were sent, and 4 ids are in the log twice.",
  "command": "pull=repos/reed/reminders/pulls/63 event=COMMENT",
  "script": "github-review.sh"
}
```

| Field | What it has |
| --- | --- |
| `title` | What it is, in a line |
| `to` | The person it is for, or else the place, such as "GitHub, issue 57" |
| `context` | For the person alone: why this is before them, and what they need to judge it |
| `text` | What is sent, in Markdown. Leave it out when the remarks say it all |
| `remarks`, `change` | What is said at lines of code, and the change that has those lines |
| `evidence` | A few lines that back the text: what you ran and what it printed, or a link. Leave it out when there is nothing |
| `command`, `script` | What sends it |
| `last_line` | `false` only where the repository's rules want no line about an AI agent. Otherwise "after human review" or "after human edits" is added for you, so write none yourself |

## The text

Just say the thing, as a person would to somebody they work with. What you want from them or what is so comes first, then why. No headings or lists in a few sentences, no praise that you do not mean, and nothing said twice. What a remark says is not in the text again.

## The context

The person has seen nothing of this, and may read it on a phone between two other things. The first sentence tells them why this text is before them: who waits for what, and what the text does about it. "Tomas asked you to review how reminders are sent, and this asks him for one change before he merges." A list shows that sentence alone, so it has to be enough by itself.

Then, in a few sentences, what they have to know to say yes or no: what you found and how, what the text commits them to, and what you are not sure of. Do not tell them what the text says, since it stands below.

## Remarks

A remark is at one to three lines that the diff of the change shows, as on a pull request. You write where, and the code is read from git.

- `lines` is "12" or "12-14", in the file as it is after the change. For a removed line, give `"side": "before"` and its number before the change.
- `change` is for all remarks, or stands in a remark that has another one. `to` is the commit that it ends at, and `from` what it is compared with: for a pull request, the tip of the branch that it goes into. Without `from`, only the last commit counts. Both are ids of commits, as `git rev-parse` prints them. Fetch them first: `git fetch origin pull/63/head` for a pull request.
- The answer of `file_outbox_text` shows the lines that each remark is at. Hold them against what you meant.

**To answer a review comment,** write a remark at the same lines, and say in `answers` what you answer. All answers to one review go into one text, which then often needs no `text`:

```json
{
  "path": "src/reminders.py",
  "lines": "58",
  "change": { "from": "5b1e0c7", "to": "9f3a2d4" },
  "text": "I'd rather keep the minute. The mail server turns us away when we ask more often, and nobody has complained about a late reminder.",
  "answers": {
    "id": "PRRT_kwDOABCD1234",
    "who": "Nora Lind",
    "text": "Can we look every ten seconds here?"
  }
}
```

`id` is that of the thread, which starts with `PRRT_`, and not the number of the comment. This lists the threads of a pull request, each with its lines and the commit that they are in, which is the `to` of the remark's `change`:

```sh
gh api graphql -f owner=OWNER -f repo=REPO -F number=NUMBER -f query='query($owner: String!, $repo: String!, $number: Int!) {
  repository(owner: $owner, name: $repo) { pullRequest(number: $number) { baseRefOid reviewThreads(first: 100) { nodes {
    id isResolved path diffSide originalStartLine originalLine
    comments(first: 50) { nodes { author { login } body originalCommit { oid } } } } } } } }'
```

## What sends it

`script` names one of these, and `command` has the line that goes before it. They need `gh` and `jq`.

| What | `script` | `command` |
| --- | --- | --- |
| A review, answers to review comments, or both | `github-review.sh` | `pull=repos/OWNER/REPO/pulls/NUMBER event=COMMENT`. The event can be `APPROVE` or `REQUEST_CHANGES` too, when the person wants that |
| A comment on an issue or a pull request | `github-comment.sh` | `comments=repos/OWNER/REPO/issues/NUMBER/comments` |
| The release of a tag that is on GitHub | `github-release.sh` | `repo=OWNER/REPO tag=v1.2.0 title='1.2.0'` |

For anything else, write `command` yourself, or a script beside `outbox.json` that `script` names. The person reads all of it before they approve, so keep it short.

- It gets the text on its standard input, and runs in an empty folder, in the person's login shell, for a minute at most. With remarks it gets JSON: `{"commit", "text", "remarks": [{"path", "side", "first", "last", "text"} or {"answers", "text"}]}`.
- It ends with 0 when the text was sent, and with 75 when it does not know, such as when no answer came. Anything else says that it was not sent.
- It takes the text from there and nowhere else, or what is sent is not what the person approved. Put no key into it.

## When it comes back

- **Comments** come with their numbers and places. The next version is the answer: file it whole, with `replaces`. Write the context anew: its first sentence still says why the text is before them, since a list shows it, and what you changed comes after that. Where a comment asks something, or you think it is wrong, say so there, and not in the ticket.
- **The person changed the words:** then the newest version is theirs. Read it with `read_outbox_text`, keep their words, and make yours from it.
- **The command failed:** read what it printed. File the next version when the command was wrong, and else leave it to the person.
- **Nobody knows whether it was sent:** leave it. The person looks there first.
- **The person said no:** do not file another one unless they ask for it.
- **You found a mistake while it waits:** file the next version. When it should not be sent any more, take it back.
