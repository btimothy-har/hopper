---
name: walkthrough
description: "Use before you make a walkthrough, which leads the person through a change or a plan one stop at a time, and when you answer comments on one: how to write walkthrough.json, what shows a point best, pointing at places, and when to make a page of your own"
---

# Walkthroughs

A walkthrough leads a person through your work, one stop at a time: a few words, and beside them what shows it best. They were not there, and may read it on a phone. You write the content, and the page is drawn for you.

1. **Run the work first** and keep what it printed, measured or drew, before and after the change where you can. What you show has to come from there.
2. **Write `walkthrough.json`** into a new folder outside the repository, such as in the temporary folder. Long content and pictures go into files next to it.
3. **Call `make_walkthrough` once the files are written,** and never together with the call that writes or changes them: the two may run at the same time. It says what does not fit. Put that right and make it again: the new one takes the place of the old.
4. **Name it where you tell of the work,** by its number, such as W12. Nobody hears of it otherwise.

```json
{
  "title": "Thumbnails are made once",
  "stops": [
    {
      "title": "The second visit is fast",
      "words": "Each visit made every thumbnail again.\n\n(A) Now a thumbnail is kept, under the picture's own hash.\n\n(B) A picture that changes gets a new hash, so an old thumbnail is never shown.",
      "show": [
        {
          "kind": "table",
          "name": "Time for one page",
          "from": "Measured on 40 pictures",
          "versions": [
            { "name": "Before", "text": "visit,ms\nfirst,812\nsecond,807" },
            { "name": "Now", "text": "visit,ms\nfirst,820\nsecond,31" }
          ],
          "points": { "A": "second" }
        },
        {
          "kind": "code",
          "name": "Where it is kept",
          "file": "src/thumbs.py",
          "lines": "10-32",
          "points": { "B": "key = sha256(picture)" }
        }
      ]
    }
  ]
}
```

## Stops

Three to six, in the order that makes sense to somebody who was not there: the reason first, then the change, then what could go wrong or what they have to decide. A title says what is so, such as "The second visit is fast". `words` are two to five plain sentences in Markdown. Show one or two things at each stop, the ones that explain best. That is often not the code.

## Which change it shows

Say nothing, and it shows your work in progress: the files of your working copy as they are now, and what they change. For anything else, name the change beside `title`. This is a pull request that is merged:

```json
{
  "title": "Thumbnails are made once",
  "change": { "name": "Pull request 12", "to": "7113638", "pulls": ["https://git.example/pulls/12"] },
  "stops": [
    { "title": "The second visit is fast", "words": "Each visit made every thumbnail again. Now a thumbnail is kept." }
  ]
}
```

- `name` is what the page calls it, in your words: "Pull request 12", "6 commits on main".
- `to` is the commit where the change ends. All code is shown as it is there, wherever your working copy is.
- `from` is the commit to compare with. Without it, that is the one before `to`, on the side of main.
- `pulls` has the whole address of each pull request that it shows. Look them up, and leave `pulls` out when there are none.

`to` and `from` are ids of commits, as `git rev-parse` prints them, and never the name of a branch. Fetch first when a commit is not here yet.

| What you show | What you write |
| --- | --- |
| Merged as one commit, or with a merge commit | `to`: that commit on main |
| Several commits in a row on main | `from`: the last commit before them. `to`: the last of them |
| Several pull requests that are merged | `from`: the last commit before the first of them. `to`: the last of them. `pulls`: all their addresses |
| A branch or an open pull request | `from`: the tip of main. `to`: the tip of the branch. What main did since is left out |
| Code as it stands, without a change | The same commit as `from` and `to` |

The answer of `make_walkthrough` lists the commits that were compared. Hold them against what you meant. Take the narrowest range: `to` is the last commit that belongs to the change, which is often not the newest on main. When commits of other work lie in between, say at a stop which files belong to them.

## Things to show

Each has a `kind`, a `name` of its own, and its content: `text` for a short one, or `file` for one next to `walkthrough.json`. `from` says in a few words where it comes from, such as "Run at 14:47". Show only what you ran, measured or read. When you made something up to explain, say so in `from`: "Example".

| `kind` | Content | A place in it |
| --- | --- | --- |
| `code` | `file` is a path from the top of the repository, and `lines` the part to show, such as `"10-32"`. Never copy code: it is taken from git, with what changed. | A piece of the line, or line numbers: `"12-18"` |
| `text` | Any output: a command and what it printed, a log, a query plan. | A piece of the line, or line numbers |
| `table` | CSV with a head line. The first column names the row. | What the first column says, or the row's number |
| `chart` | CSV as for a table: the first column goes along the bottom, and each other column is a series. `draw` is `"bars"` or `"lines"`. | What the first column says |
| `diagram` | Mermaid. | The words on a box or an arrow |
| `pictures` | `steps`, a list with a `file` and a caption in `text` for each: PNG, JPEG, GIF, WebP or SVG. | The caption, or the step's number |
| `link` | `url`, the address of something that they can open now. | None |
| `page` | HTML of your own, for what the others cannot show. | The label that you gave a part |

**Versions.** When a thing differs between two states, give it `versions` in place of one content: a list, each with a `name` and its own content. The person switches between them in the same place. "Before" and "Now" are usual, and any names will do. Code needs none.

**Letters.** To point at a place, write `(A)` at the start of the paragraph that speaks about it. Then name the place in the thing's `points`, or in those of the one version that has it. Use each letter once in a stop, and give each one a place. Of versions the page shows "Now" first where the other is "Before", and else the first one. A letter without a place in that one is not seen there, so give it one in each version that has it, or say in its paragraph which version to look at.

**A place is words that stand there,** and a few of them are enough. Where they stand more than once, the first place counts, so take more words or a number when you mean another. Line numbers of code are those of the file as it is at the end of the change.

## A page of your own

Most walkthroughs need none. Make at most one, when somebody gets it faster by trying it than by reading a table of three rows: time, order, or numbers that act on each other, such as requests that come too fast or two people at once. The person changes one thing and sees what follows, by the same rules as the code.

It is one HTML file with its styles and scripts inside. It runs closed off: it can load nothing, so it has no library or font from elsewhere, and frames and shadow trees are taken out.

- Put `data-place="Retry delay"` on each part that somebody may want to speak about. They can comment on it, and a letter can point to it.
- Use the colours that are there, so that it fits by day and by night: `var(--text)`, `var(--muted)`, `var(--surface)`, `var(--raised)`, `var(--border)`, `var(--accent)`, `var(--good)`, `var(--bad)`. Buttons are styled.
- It has to work at the width of a phone. Open it in a browser once, where you have one.

## Comments

The person comments on places, and you get each with its number and its place, in the words you used:

```text
On W12, "Thumbnails are made once":
1. Stop 1, "Time for one page", Now, row 2 "second": Is that with an empty disk cache?
2. Stop 1, src/thumbs.py, lines 14-16: What happens when two visitors come at once?
```

Answer each with `comment_on_walkthrough` and its number in `answers`. Look or measure again before you answer, where it asks for a fact. When a comment makes you change the work, say so in the answer, and make another walkthrough once the change is done.
