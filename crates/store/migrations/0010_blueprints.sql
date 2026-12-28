-- What was called a plan is a blueprint, since the engines have a plan mode of their own. Only the names change.
ALTER TABLE plans RENAME TO blueprints;
DROP INDEX plans_by_job;
CREATE INDEX blueprints_by_job ON blueprints (job_id, id);
DROP INDEX one_plan_at_a_time;
CREATE UNIQUE INDEX one_blueprint_at_a_time ON blueprints (job_id) WHERE stage IN ('working', 'checking', 'held');
UPDATE deliveries SET news = 'blueprint' WHERE news = 'plan';
UPDATE changes
SET body = json_object('type', 'blueprint_changed', 'blueprint_id', body ->> 'plan_id')
WHERE body ->> 'type' = 'plan_changed';
