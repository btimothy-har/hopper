-- The summary for the person is one text now, written from the newest posts. Those in parts go: each open channel gets a
-- new one in one run.
DROP TABLE channel_summary_points;
DROP TABLE channel_summaries;

CREATE TABLE channel_summaries (
    conversation_id INTEGER PRIMARY KEY REFERENCES conversations (id),
    -- One or two paragraphs, with an empty line between them.
    text TEXT NOT NULL CHECK (text <> ''),
    -- The newest post that was read for it.
    through INTEGER NOT NULL REFERENCES posts (id),
    -- When the posts were read. One that came later is not in it.
    as_of INTEGER NOT NULL
) STRICT;
