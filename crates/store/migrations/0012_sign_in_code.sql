-- The one sign-in code that can be open: a short name for a link, whose row in `tokens` says until when it works and
-- whether it was used. A code that ends takes its link along.
CREATE TABLE sign_in_code (
    only INTEGER PRIMARY KEY CHECK (only = 1),
    link_id TEXT NOT NULL REFERENCES tokens (id) ON DELETE CASCADE,
    -- Keeps the digits out of sight. Whoever can read this file could still try all million.
    hash TEXT NOT NULL,
    wrong_tries INTEGER NOT NULL DEFAULT 0 CHECK (wrong_tries BETWEEN 0 AND 4)
) STRICT;
