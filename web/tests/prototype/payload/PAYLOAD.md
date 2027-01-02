# Write a walkthrough of your change

A walkthrough leads a person through a change, one stop at a time: a few words, and beside them what shows it best. You
write the content, and the page is drawn for you. Write one file, `walkthrough.json`. Long content goes into files next
to it.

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

Three to six, in the order that makes sense to somebody who was not there: the reason first, then the change, then what
could go wrong. A title says what is so, such as "The second visit is fast". `words` are two to five plain sentences in
Markdown. Show one or two things for each stop, and the one that explains best, which is often not the code.

## Things to show

Every thing has a `kind`, a `name`, and its content: `text` for a short one, or `file` for one next to
`walkthrough.json`. `from` says in a few words where it comes from, such as "Run at 14:47". Show only what you ran,
measured or read. When you made something up to explain, say so in `from`: "Example".

| `kind`     | Content                                                                                                                                        | A place in it                                   |
| ---------- | ---------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------- |
| `code`     | `file` is a path in the repository, and `lines` the part to show, such as `"10-32"`. Never copy code: it is taken from git, with what changed. | A piece of the line's text, or lines: `"12-18"` |
| `text`     | Any output: a command and what it printed, a log, a query plan.                                                                                | A piece of the line's text, or lines            |
| `table`    | CSV with a head line. The first column names the row.                                                                                          | What the first column says, or the row's number |
| `chart`    | CSV as for a table: the first column goes along the bottom, and each other column is a series. `draw` is `"bars"` or `"lines"`.                | What the first column says                      |
| `diagram`  | Mermaid.                                                                                                                                       | The words on a box or an arrow                  |
| `pictures` | `steps`, a list with a `file` and a caption in `text` for each.                                                                                | The caption, or the step's number               |
| `link`     | `url` of something that runs now.                                                                                                              | None                                            |
| `page`     | HTML of your own, for whatever the others cannot show.                                                                                         | The label that you gave a part                  |

**Versions.** When a thing differs between two states, give it `versions` instead of one content: a list, each with a
`name` and its own content. The person switches between them in the same place, and what differs is marked. "Before" and
"Now" are usual, and any names and any number will do. Code needs none.

**Letters.** To point at a place, write `(A)` in the words, at the start of the paragraph that speaks about it. Then
name the place in the thing's `points`, or in those of the one version that has it. Use each letter once in a stop.

**A place is words that stand there,** and a few of them are enough. Where they stand twice, the first place counts, so
take more words or a line number when you mean another. Every letter in the words needs its place: one without is left
as plain words. Line numbers of code are those of the file as it is now.

## A page of your own

Ask of each change: would somebody get it faster by trying it? That is so when it is about time, order, or numbers that
act on each other: requests that come too fast, two people at once, a limit to move. Then make a small page where the
person changes one thing and sees what follows, by the same rules as the code. A list of made-up cases in a table is a
sign that you need one. What only has to be read needs none.

It is one HTML file with its styles and scripts inside. It runs closed off: it loads nothing and reaches nothing.

- Put `data-place="Retry delay"` on each part that somebody may want to speak about. The person can put a note on it,
  and a letter can point to it.
- Use the colours that are there, so that it fits by day and by night: `var(--text)`, `var(--muted)`,
  `var(--surface)`, `var(--raised)`, `var(--border)`, `var(--accent)`, `var(--good)`, `var(--bad)`. Buttons are styled.
- It has to work at the width of a phone.

## What comes back

The person puts notes on places, and you get each with its place, in the words you used:

```text
Stop 1, "Time for one page", Now, row 2 "second": Is that with an empty disk cache?
Stop 1, src/thumbs.py, lines 14-16: What happens when two visitors come at once?
```

Files of the change that no stop shows are listed for the person at the end, so you need not mention them all.
