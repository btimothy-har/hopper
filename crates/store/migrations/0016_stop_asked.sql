-- Set while the person's Stop of this session is under way: what ran of it when they asked. A server that dies meanwhile
-- leaves the rest of the Stop to the next one.
ALTER TABLE sessions ADD COLUMN stopping TEXT;
