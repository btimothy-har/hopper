-- A question is a post like any other, so a post no longer says that it was one or what answered it. The posts stay.
--
-- SQLite drops no column that a check of the whole table names, so those two checks go first, in the way that 0007 has.
PRAGMA writable_schema = ON;
UPDATE sqlite_schema
SET sql = replace(replace(sql, ',
    CHECK (asks = 0 OR author_kind = ''agent'')', ''), ',
    CHECK (answered_by IS NULL OR asks = 1)', '')
WHERE type = 'table' AND name = 'posts';
PRAGMA writable_schema = RESET;
ALTER TABLE posts DROP COLUMN asks;
ALTER TABLE posts DROP COLUMN answered_by;
