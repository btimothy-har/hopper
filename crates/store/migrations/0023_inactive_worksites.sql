-- When the person made the worksite inactive. Nothing of it starts or costs a model run from then until it is active
-- again.
ALTER TABLE worksites ADD COLUMN inactive_at INTEGER;
