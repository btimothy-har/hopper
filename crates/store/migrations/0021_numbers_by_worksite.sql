-- Notes and posts are numbered by worksite, as tickets are, so that they keep their numbers when a worksite moves into
-- another store. What is there keeps the number that people, agents and summaries know it by: its old id.

-- A note is known by its number alone.
CREATE TABLE notes_by_worksite (
    worksite TEXT NOT NULL REFERENCES worksites (key),
    number INTEGER NOT NULL CHECK (number > 0),
    floor_id TEXT NOT NULL REFERENCES floors (id),
    text TEXT NOT NULL,
    evidence TEXT,
    standing_rule INTEGER NOT NULL CHECK (standing_rule IN (0, 1)),
    at INTEGER NOT NULL,
    struck_at INTEGER,
    struck_reason TEXT,
    key TEXT UNIQUE,
    PRIMARY KEY (worksite, number),
    CHECK ((struck_at IS NULL) = (struck_reason IS NULL))
) STRICT;
INSERT INTO notes_by_worksite
    (worksite, number, floor_id, text, evidence, standing_rule, at, struck_at, struck_reason, key)
SELECT worksite, id, floor_id, text, evidence, standing_rule, at, struck_at, struck_reason, key FROM scratchpad_entries;
DROP TABLE scratchpad_entries;
ALTER TABLE notes_by_worksite RENAME TO scratchpad_entries;

-- A post keeps its id, by which the store and the web app know it. Its number is what agents see and quote. Within a
-- conversation both have the same order.
ALTER TABLE worksites ADD COLUMN last_post INTEGER NOT NULL DEFAULT 0;
ALTER TABLE posts ADD COLUMN number INTEGER CHECK (number > 0);
UPDATE posts SET number = id;
CREATE UNIQUE INDEX posts_by_number ON posts (conversation_id, number);
UPDATE worksites SET last_post = (
    SELECT COALESCE(MAX(s.id), 0) FROM posts s JOIN conversations c ON c.id = s.conversation_id
    WHERE c.worksite = worksites.key
);
CREATE TRIGGER every_post_has_a_number BEFORE INSERT ON posts WHEN NEW.number IS NULL
BEGIN
    SELECT RAISE(ABORT, 'a post needs a number');
END;
