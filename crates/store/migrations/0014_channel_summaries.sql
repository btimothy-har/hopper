-- What the person sees on top of a channel when they come back to it. One for each channel, written anew each time. The
-- table `summaries` holds another one, for foremen.
CREATE TABLE channel_summaries (
    conversation_id INTEGER PRIMARY KEY REFERENCES conversations (id),
    -- The newest post that is in it. So is every one before that.
    through INTEGER NOT NULL REFERENCES posts (id),
    -- Every post until then is in it.
    as_of INTEGER NOT NULL,
    context TEXT NOT NULL CHECK (context <> '')
) STRICT;

CREATE TABLE channel_summary_points (
    conversation_id INTEGER NOT NULL REFERENCES channel_summaries (conversation_id) ON DELETE CASCADE,
    part TEXT NOT NULL CHECK (part IN ('waiting', 'recap', 'decided')),
    position INTEGER NOT NULL,
    text TEXT NOT NULL CHECK (text <> ''),
    -- The post that it rests on.
    post_id INTEGER NOT NULL REFERENCES posts (id),
    PRIMARY KEY (conversation_id, part, position)
) STRICT, WITHOUT ROWID;
