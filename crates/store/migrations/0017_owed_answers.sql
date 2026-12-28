-- What a call that waits is to be answered, from the moment that the store has it until the agent is known to have read
-- it. A server that dies meanwhile leaves the next one to look, and to post what the agent does not have.
CREATE TABLE owed_answers (
    agent_id TEXT NOT NULL REFERENCES agents (id),
    -- As the agent's conversation names the call.
    call TEXT NOT NULL,
    text TEXT NOT NULL,
    PRIMARY KEY (agent_id, call)
) STRICT;
