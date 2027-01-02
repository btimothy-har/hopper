-- A text that an agent wrote for others in the person's name waits here until they approve it (decision 140).
ALTER TABLE worksites ADD COLUMN last_text INTEGER NOT NULL DEFAULT 0;

CREATE TABLE outbox_texts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    worksite TEXT NOT NULL REFERENCES worksites (key),
    number INTEGER NOT NULL CHECK (number > 0),
    ticket_id INTEGER NOT NULL REFERENCES tickets (id),
    -- It hears of what happens to the text.
    author_agent TEXT NOT NULL REFERENCES agents (id),
    at INTEGER NOT NULL,
    -- In JSON, as the rules decided it: the newest version, how often it was approved, and what it waits for.
    standing TEXT NOT NULL,
    last_comment INTEGER NOT NULL DEFAULT 0,
    UNIQUE (worksite, number)
) STRICT;
CREATE INDEX outbox_texts_by_ticket ON outbox_texts (ticket_id, number);

-- A row here never changes.
CREATE TABLE outbox_versions (
    text_id INTEGER NOT NULL REFERENCES outbox_texts (id),
    number INTEGER NOT NULL CHECK (number > 0),
    -- The person, when they edited it.
    author_kind TEXT NOT NULL CHECK (author_kind IN ('human', 'agent')),
    author_agent TEXT REFERENCES agents (id),
    at INTEGER NOT NULL,
    -- All of it in JSON, with the lines of code that its remarks are at.
    content TEXT NOT NULL,
    -- Chosen by the sender, so that sending the same thing twice writes it once.
    key TEXT UNIQUE,
    PRIMARY KEY (text_id, number),
    CHECK ((author_kind = 'agent') = (author_agent IS NOT NULL))
) STRICT;

-- Only the person writes one.
CREATE TABLE outbox_comments (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    text_id INTEGER NOT NULL REFERENCES outbox_texts (id),
    -- Counts in its text. One that was taken back leaves a gap.
    number INTEGER NOT NULL CHECK (number > 0),
    -- The version that it is about.
    version INTEGER NOT NULL CHECK (version > 0),
    -- What of that version, in JSON.
    about TEXT NOT NULL,
    text TEXT NOT NULL CHECK (text <> ''),
    at INTEGER NOT NULL,
    -- The post in the ticket that it was sent with. Until then only the person sees it.
    post_id INTEGER REFERENCES posts (id),
    key TEXT UNIQUE,
    UNIQUE (text_id, number),
    FOREIGN KEY (text_id, version) REFERENCES outbox_versions (text_id, number)
) STRICT;
CREATE INDEX outbox_comments_by_post ON outbox_comments (post_id) WHERE post_id IS NOT NULL;
