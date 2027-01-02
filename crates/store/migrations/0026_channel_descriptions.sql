-- What belongs in a channel, in one line. Empty where nobody has said. Only a channel has one.
ALTER TABLE conversations ADD COLUMN description TEXT NOT NULL DEFAULT ''
    CHECK (description = '' OR channel IS NOT NULL);
