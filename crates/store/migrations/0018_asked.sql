-- What somebody asked to be done with an agent, while it is under way. A server that dies meanwhile leaves the rest to the
-- next one. What ran of the agent then is in the same row, so there is no note of it without something asked for.
CREATE TABLE asked (
    agent_id TEXT PRIMARY KEY REFERENCES agents (id),
    wish TEXT NOT NULL CHECK (wish IN ('stop', 'restart', 'close')),
    -- What is still to be ended, as the machine noted it. Absent once nothing of it runs, or when nothing did.
    runs TEXT,
    -- Only what runs is stopped, and once that has ended, nothing is left of a Stop.
    CHECK (wish <> 'stop' OR runs IS NOT NULL)
) STRICT, WITHOUT ROWID;

INSERT INTO asked (agent_id, wish, runs)
SELECT agent_id, 'stop', stopping FROM sessions WHERE stopping IS NOT NULL AND ended_at IS NULL;
ALTER TABLE sessions DROP COLUMN stopping;

-- Nothing is under way with an agent that was closed.
CREATE TRIGGER nothing_asked_of_a_closed_agent BEFORE INSERT ON asked
WHEN EXISTS (
    SELECT 1 FROM agents a JOIN floors d ON d.id = a.floor_id LEFT JOIN jobs b ON b.id = a.job_id
    WHERE a.id = NEW.agent_id AND COALESCE(b.closed_at, d.ended_at) IS NOT NULL
)
BEGIN
    SELECT RAISE(ABORT, 'that agent was closed');
END;
CREATE TRIGGER no_job_closed_with_something_asked BEFORE UPDATE OF closed_at ON jobs
WHEN NEW.closed_at IS NOT NULL
    AND EXISTS (SELECT 1 FROM asked q JOIN agents a ON a.id = q.agent_id WHERE a.job_id = NEW.id)
BEGIN
    SELECT RAISE(ABORT, 'something is still asked of its agent');
END;
CREATE TRIGGER no_floor_ended_with_something_asked BEFORE UPDATE OF ended_at ON floors
WHEN NEW.ended_at IS NOT NULL
    AND EXISTS (SELECT 1 FROM asked q JOIN agents a ON a.id = q.agent_id WHERE a.floor_id = NEW.id)
BEGIN
    SELECT RAISE(ABORT, 'something is still asked of its agent');
END;
