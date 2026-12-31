-- What the person wants the foreman of a worksite to look at, and when. They belong to the worksite, so the next foreman
-- has them too.
CREATE TABLE routines (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    worksite TEXT NOT NULL REFERENCES worksites (key),
    name TEXT NOT NULL COLLATE NOCASE CHECK (name <> ''),
    -- The person's own.
    words TEXT NOT NULL CHECK (words <> ''),
    -- The channel to post in when there is something to say.
    conversation_id INTEGER NOT NULL REFERENCES conversations (id),
    -- A bit for each day of the week, Monday being the lowest.
    days INTEGER NOT NULL CHECK (days BETWEEN 1 AND 127),
    -- Since midnight, on the clocks of the zone.
    minute INTEGER NOT NULL CHECK (minute BETWEEN 0 AND 1439),
    zone TEXT NOT NULL CHECK (zone <> ''),
    -- When it is due next. Absent while it is switched off.
    next_at INTEGER,
    last_run_at INTEGER,
    UNIQUE (worksite, name)
) STRICT;
