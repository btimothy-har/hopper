-- When the person stopped an agent. It then stays so until somebody starts it again, and is told apart from one whose
-- program ended, which has `ended_at`.
ALTER TABLE agents ADD COLUMN stopped_at INTEGER CHECK (stopped_at IS NULL OR ended_at IS NULL);
