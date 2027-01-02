-- An agent leads the person through its work, and they comment on any part of it (decision 136). A walkthrough is written
-- once, whole, and never changes. Only what stands at its end does: how far its comments are, and how far they were read.
ALTER TABLE worksites ADD COLUMN last_walkthrough INTEGER NOT NULL DEFAULT 0;

CREATE TABLE walkthroughs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    worksite TEXT NOT NULL REFERENCES worksites (key),
    number INTEGER NOT NULL CHECK (number > 0),
    ticket_id INTEGER NOT NULL REFERENCES tickets (id),
    author_agent TEXT NOT NULL REFERENCES agents (id),
    at INTEGER NOT NULL,
    title TEXT NOT NULL CHECK (title <> ''),
    -- Chosen by the sender, so that sending the same thing twice writes it once.
    key TEXT UNIQUE,
    last_comment INTEGER NOT NULL DEFAULT 0,
    -- The newest comment that the person has read.
    read_through INTEGER NOT NULL DEFAULT 0 CHECK (read_through <= last_comment),
    -- A list in JSON, in the one tidy form that the rules make.
    stops TEXT NOT NULL,
    UNIQUE (worksite, number)
) STRICT;
CREATE INDEX walkthroughs_by_ticket ON walkthroughs (ticket_id, number);

CREATE TABLE walkthrough_files (
    walkthrough_id INTEGER NOT NULL REFERENCES walkthroughs (id),
    -- As the stops name it.
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    content BLOB NOT NULL,
    PRIMARY KEY (walkthrough_id, name)
) STRICT;

-- The diff as it was when the walkthrough was made, and the files that a stop shows and that had not changed.
CREATE TABLE walkthrough_changes (
    walkthrough_id INTEGER NOT NULL REFERENCES walkthroughs (id),
    path TEXT NOT NULL,
    -- Where it was before, when it moved.
    was TEXT,
    kind TEXT NOT NULL,
    added INTEGER NOT NULL,
    removed INTEGER NOT NULL,
    -- Why some of it is not there, if so.
    cut TEXT,
    -- Its lines, in JSON.
    parts TEXT NOT NULL,
    PRIMARY KEY (walkthrough_id, path)
) STRICT;

CREATE TABLE walkthrough_comments (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    walkthrough_id INTEGER NOT NULL REFERENCES walkthroughs (id),
    -- Counts in its walkthrough. One that was taken back leaves a gap.
    number INTEGER NOT NULL CHECK (number > 0),
    author_kind TEXT NOT NULL CHECK (author_kind IN ('human', 'agent')),
    author_agent TEXT REFERENCES agents (id),
    -- What it is about, in JSON, or the comment that it answers.
    about TEXT,
    answers INTEGER REFERENCES walkthrough_comments (id),
    text TEXT NOT NULL CHECK (text <> ''),
    at INTEGER NOT NULL,
    -- The post in the ticket that it was sent with. Until then only the person sees it.
    post_id INTEGER REFERENCES posts (id),
    key TEXT UNIQUE,
    UNIQUE (walkthrough_id, number),
    CHECK ((author_kind = 'agent') = (author_agent IS NOT NULL)),
    CHECK ((about IS NULL) = (answers IS NOT NULL)),
    CHECK (author_kind = 'human' OR post_id IS NOT NULL)
) STRICT;
CREATE INDEX walkthrough_comments_by_post ON walkthrough_comments (post_id) WHERE post_id IS NOT NULL;
