-- What a job was told when a ticket was assigned to it, by the newest assignment. Claiming uses the assignment up, and
-- finishing the ticket has to know this still.
CREATE TABLE ticket_briefings (
    ticket_id INTEGER NOT NULL REFERENCES tickets (id),
    job_id TEXT NOT NULL REFERENCES jobs (id),
    -- Absent when whoever assigned it did not say.
    blueprint TEXT CHECK (blueprint IN ('needed', 'not_needed')),
    -- The job's newest blueprint that was over by then. One that is needed has to be newer.
    after INTEGER NOT NULL,
    PRIMARY KEY (ticket_id, job_id)
) STRICT, WITHOUT ROWID;
