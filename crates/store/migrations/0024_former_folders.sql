-- Where a worksite was before its folder was changed, so that an old address still leads to it.
CREATE TABLE former_folders (
    folder TEXT PRIMARY KEY,
    worksite TEXT NOT NULL REFERENCES worksites (key),
    -- `settings.json` may still have entries under the old folder. They are taken away once the change is committed.
    has_settings INTEGER NOT NULL DEFAULT 1 CHECK (has_settings IN (0, 1)),
    CHECK (folder <> worksite)
) STRICT, WITHOUT ROWID;

-- A folder that is a worksite now is meant by its address, whatever was there before.
CREATE TRIGGER an_added_folder_is_no_former_one AFTER INSERT ON worksites
BEGIN
    DELETE FROM former_folders WHERE folder = NEW.key;
END;
CREATE TRIGGER a_new_folder_is_no_former_one BEFORE UPDATE OF key ON worksites
BEGIN
    DELETE FROM former_folders WHERE folder = NEW.key;
END;
