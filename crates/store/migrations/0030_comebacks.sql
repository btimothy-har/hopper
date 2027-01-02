-- The Foremen whose program ended although nobody asked for that, and that Hopper starts again.
CREATE TABLE comebacks (
    agent_id TEXT PRIMARY KEY REFERENCES agents (id),
    -- How often it was started again since it last stayed up.
    tries INTEGER NOT NULL CHECK (tries >= 0),
    -- When its program ended and how: an exit code, 'killed' or 'lost'. Kept until a session of it calls, which is told.
    away_since INTEGER,
    ending TEXT,
    -- When the next try is due. Absent while one is under way, and while it runs.
    due_at INTEGER,
    CHECK ((away_since IS NULL) = (ending IS NULL)),
    CHECK (due_at IS NULL OR away_since IS NOT NULL)
) STRICT, WITHOUT ROWID;

-- Whoever is stopped or closed stays so, whichever way that came.
CREATE TRIGGER no_comeback_of_a_stopped_agent AFTER UPDATE OF stopped_at ON agents
WHEN NEW.stopped_at IS NOT NULL
BEGIN
    DELETE FROM comebacks WHERE agent_id = NEW.id;
END;
CREATE TRIGGER no_comeback_on_a_closed_floor AFTER UPDATE OF ended_at ON floors
WHEN NEW.ended_at IS NOT NULL
BEGIN
    DELETE FROM comebacks WHERE agent_id IN (SELECT id FROM agents WHERE floor_id = NEW.id);
END;
