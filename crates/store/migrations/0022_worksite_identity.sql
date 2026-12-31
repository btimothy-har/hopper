-- What a worksite is known by when it moves to another store, where its folder is another one. Two that say the same
-- are the same worksite, so a store never holds one twice.
ALTER TABLE worksites ADD COLUMN identity TEXT NOT NULL DEFAULT '';
UPDATE worksites SET identity = lower(hex(randomblob(16)));
CREATE UNIQUE INDEX worksites_by_identity ON worksites (identity);
