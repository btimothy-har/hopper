-- A row says that an earlier Hopper served this store, and that the engines it ran with are not all written into the
-- settings yet, for all and for each worksite (decision 134). A served store holds a key. A new one cannot hold one while it is brought up,
-- also when that was cut off part of the way.
CREATE TABLE unwritten_engines (one INTEGER PRIMARY KEY CHECK (one = 1)) STRICT;

INSERT INTO unwritten_engines SELECT 1 WHERE EXISTS (SELECT 1 FROM tokens WHERE kind = 'key');
