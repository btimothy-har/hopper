-- Which change a walkthrough shows, in JSON: the commits that were compared, and what its maker calls it. Without it
-- nobody knows, as in those from before, or it shows none, as a plan does.
ALTER TABLE walkthroughs ADD COLUMN shows TEXT;
