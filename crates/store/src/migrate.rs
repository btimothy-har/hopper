use crate::{Result, StoreError};
use rusqlite::{Connection, TransactionBehavior};
use std::fs::OpenOptions;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::time::Duration;

/// Applied in order, each in one transaction with the number it brings the file to. Once a version has shipped, its
/// entries here never change again.
pub(crate) const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/0001_start.sql"),
    include_str!("../migrations/0002_leftovers.sql"),
    include_str!("../migrations/0003_engines.sql"),
    include_str!("../migrations/0004_job_levels.sql"),
    include_str!("../migrations/0005_questions.sql"),
    include_str!("../migrations/0006_worksites.sql"),
    include_str!("../migrations/0007_attachments.sql"),
    include_str!("../migrations/0008_summaries.sql"),
    include_str!("../migrations/0009_no_questions.sql"),
    include_str!("../migrations/0010_blueprints.sql"),
    include_str!("../migrations/0011_briefings.sql"),
    include_str!("../migrations/0012_sign_in_code.sql"),
    include_str!("../migrations/0013_ticket_dots.sql"),
    include_str!("../migrations/0014_channel_summaries.sql"),
    include_str!("../migrations/0015_stopped_by_person.sql"),
    include_str!("../migrations/0016_stop_asked.sql"),
    include_str!("../migrations/0017_owed_answers.sql"),
    include_str!("../migrations/0018_asked.sql"),
    include_str!("../migrations/0019_plain_summaries.sql"),
    include_str!("../migrations/0020_routines.sql"),
    include_str!("../migrations/0021_numbers_by_worksite.sql"),
    include_str!("../migrations/0022_worksite_identity.sql"),
    include_str!("../migrations/0023_inactive_worksites.sql"),
    include_str!("../migrations/0024_former_folders.sql"),
    include_str!("../migrations/0025_unwritten_engines.sql"),
    include_str!("../migrations/0026_channel_descriptions.sql"),
    include_str!("../migrations/0027_walkthroughs.sql"),
    include_str!("../migrations/0028_what_a_walkthrough_shows.sql"),
    include_str!("../migrations/0029_outbox.sql"),
    include_str!("../migrations/0030_comebacks.sql"),
];

pub(crate) fn connect(path: &Path) -> Result<Connection> {
    let broken = |what: &str, e: &dyn std::fmt::Display| {
        StoreError::Broken(format!("{what} {}: {e}", path.display()))
    };
    make_private(path)?;
    let connection = Connection::open(path).map_err(|e| broken("open", &e))?;
    connection.busy_timeout(Duration::from_secs(5))?;
    // FULL: once a write is answered, it is on the disk, also when the machine loses power.
    connection.execute_batch(
        "PRAGMA journal_mode = WAL; PRAGMA synchronous = FULL; PRAGMA foreign_keys = ON;",
    )?;
    Ok(connection)
}

/// Makes the file if there is none, and lets only its owner read it. Done here and not by SQLite, so the file is never
/// readable by others, not even for a moment.
pub(crate) fn make_private(path: &Path) -> Result<()> {
    let broken = |what: &str, e: std::io::Error| {
        StoreError::Broken(format!("{what} {}: {e}", path.display()))
    };
    let file = OpenOptions::new()
        .read(true)
        .append(true)
        .create(true)
        .mode(0o600)
        .open(path)
        .map_err(|e| broken("open", e))?;
    file.set_permissions(PermissionsExt::from_mode(0o600))
        .map_err(|e| broken("protect", e))
}

pub(crate) fn schema_of(connection: &Connection) -> Result<u32> {
    Ok(connection.query_row("PRAGMA user_version", [], |r| r.get(0))?)
}

pub(crate) fn migrate(connection: &mut Connection) -> Result<()> {
    migrate_with(connection, MIGRATIONS)
}

pub(crate) fn migrate_with(connection: &mut Connection, migrations: &[&str]) -> Result<()> {
    let known = u32::try_from(migrations.len()).expect("a short list");
    let found = schema_of(connection)?;
    if found > known {
        return Err(StoreError::Broken(format!(
            "this store is at version {found} and this Hopper knows only {known}: install a newer Hopper"
        )));
    }
    if found == 0 {
        let tables: i64 =
            connection.query_row("SELECT COUNT(*) FROM sqlite_schema", [], |r| r.get(0))?;
        if tables > 0 {
            return Err(StoreError::Broken(
                "this file is a database, but not one of Hopper's".to_owned(),
            ));
        }
    }
    for number in found + 1..=known {
        let sql = migrations[number as usize - 1];
        let tx = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(sql)
            .and_then(|()| tx.pragma_update(None, "user_version", number))
            .map_err(|e| StoreError::Broken(format!("bring the store to version {number}: {e}")))?;
        tx.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &str = "CREATE TABLE a (x INTEGER) STRICT; INSERT INTO a VALUES (1);";
    const TWO: &str = "ALTER TABLE a ADD COLUMN y INTEGER; UPDATE a SET y = x + 1;";

    #[test]
    fn upgrades_run_once_in_order_and_keep_the_data() {
        let mut db = Connection::open_in_memory().expect("open");
        migrate_with(&mut db, &[ONE]).expect("one");
        migrate_with(&mut db, &[ONE, TWO]).expect("two");
        migrate_with(&mut db, &[ONE, TWO]).expect("again");
        let row: (i64, i64) = db
            .query_row("SELECT x, y FROM a", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .expect("one row");
        assert_eq!(row, (1, 2));
        assert_eq!(schema_of(&db), Ok(2));
    }

    #[test]
    fn a_question_that_waits_to_be_read_becomes_a_message() {
        let mut db = Connection::open_in_memory().expect("open");
        db.pragma_update(None, "foreign_keys", false).expect("set");
        migrate_with(&mut db, &MIGRATIONS[..4]).expect("before");
        db.execute_batch(
            "INSERT INTO deliveries (post_id, agent_id, news) VALUES (1, 'a', 'question')",
        )
        .expect("insert");
        migrate_with(&mut db, MIGRATIONS).expect("after");
        let news: String = db
            .query_row("SELECT news FROM deliveries", [], |r| r.get(0))
            .expect("one row");
        assert_eq!(news, "message");
    }

    #[test]
    fn a_plan_that_was_filed_is_a_blueprint_and_so_is_the_news_of_it() {
        let mut db = Connection::open_in_memory().expect("open");
        db.pragma_update(None, "foreign_keys", false).expect("set");
        migrate_with(&mut db, &MIGRATIONS[..9]).expect("the older store");
        db.execute_batch(
            r#"INSERT INTO plans (job_id, stage, body, start_tree, step_tree, created_at, updated_at)
             VALUES ('jb_1', 'working', '{"stage":"working"}', 'a', 'b', 1, 1);
             INSERT INTO deliveries (post_id, agent_id, news) VALUES (1, 'a', 'plan'), (2, 'a', 'message');
             INSERT INTO changes (at, worksite, body) VALUES
             (1, '/w', '{"type":"plan_changed","plan_id":6}'), (1, '/w', '{"type":"worksite_added"}');"#,
        )
        .expect("what it had");
        migrate(&mut db).expect("upgrade");
        let all = |sql: &str| -> String { db.query_row(sql, [], |r| r.get(0)).expect("one row") };
        assert_eq!(all("SELECT job_id FROM blueprints"), "jb_1");
        let news = "SELECT group_concat(news, ' ' ORDER BY post_id) FROM deliveries";
        assert_eq!(all(news), "blueprint message");
        assert_eq!(
            all("SELECT group_concat(body, ' ' ORDER BY id) FROM changes"),
            r#"{"type":"blueprint_changed","blueprint_id":6} {"type":"worksite_added"}"#
        );
    }

    #[test]
    fn a_store_from_before_worksites_keeps_what_it_had() {
        let mut db = Connection::open_in_memory().expect("open");
        db.pragma_update(None, "foreign_keys", true).expect("set");
        migrate_with(&mut db, &MIGRATIONS[..5]).expect("the older store");
        db.execute_batch(
            "INSERT INTO places (key, label, added_at) VALUES ('/work/repo', 'repo', 1);
             INSERT INTO floors (id, place, created_at) VALUES ('fl_1', '/work/repo', 1);
             INSERT INTO labels (place, name, colour) VALUES ('/work/repo', 'bug', 1);
             INSERT INTO changes (at, place, body) VALUES (1, '/work/repo', '{}');",
        )
        .expect("what it had");
        migrate(&mut db).expect("upgrade");
        for table in ["floors", "labels", "changes"] {
            let query =
                format!("SELECT t.worksite FROM {table} t JOIN worksites w ON w.key = t.worksite");
            let found: String = db.query_row(&query, [], |r| r.get(0)).expect(table);
            assert_eq!(found, "/work/repo", "{table}");
        }
        let lost =
            "INSERT INTO floors (id, worksite, created_at) VALUES ('fl_2', '/work/other', 1)";
        assert!(db.execute(lost, []).is_err());
        let old = "SELECT COUNT(*) FROM sqlite_schema WHERE sql LIKE '%place%'";
        let left: i64 = db.query_row(old, [], |r| r.get(0)).expect("a count");
        assert_eq!(left, 0);
    }

    #[test]
    fn a_store_from_before_files_takes_a_post_of_a_file_alone() {
        let mut db = Connection::open_in_memory().expect("open");
        migrate_with(&mut db, &MIGRATIONS[..6]).expect("the older store");
        db.execute_batch(
            "INSERT INTO worksites (key, label, added_at) VALUES ('/work/repo', 'repo', 1);
             INSERT INTO conversations (id, worksite, channel, created_at) VALUES (1, '/work/repo', 'general', 1);
             INSERT INTO posts (conversation_id, author_kind, at, text) VALUES (1, 'human', 1, 'before');",
        )
        .expect("what it had");
        let empty =
            "INSERT INTO posts (conversation_id, author_kind, at, text) VALUES (1, ?1, 2, '')";
        assert!(db.execute(empty, ["human"]).is_err());
        migrate(&mut db).expect("upgrade");
        let empty = "INSERT INTO posts (conversation_id, author_kind, at, text, number) VALUES (1, ?1, 2, '', 2)";
        db.execute(empty, ["human"]).expect("a file alone");
        assert!(db.execute(empty, ["program"]).is_err());
        let kept: String = db
            .query_row("SELECT group_concat(text) FROM posts", [], |r| r.get(0))
            .expect("the posts");
        assert_eq!(kept, "before,");
        let state: String = db
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))
            .expect("a check");
        assert_eq!(state, "ok");
        // The schema can be changed by nobody else.
        assert!(
            db.execute("UPDATE sqlite_schema SET sql = sql", [])
                .is_err()
        );
    }

    #[test]
    fn a_store_with_old_questions_keeps_every_post() {
        let mut db = Connection::open_in_memory().expect("open");
        db.pragma_update(None, "foreign_keys", true).expect("set");
        migrate_with(&mut db, &MIGRATIONS[..4]).expect("the older store");
        db.execute_batch(
            "INSERT INTO places (key, label, added_at) VALUES ('/work/repo', 'repo', 1);
             INSERT INTO floors (id, place, created_at) VALUES ('fl_1', '/work/repo', 1);
             INSERT INTO agents (id, kind, floor_id, created_at) VALUES ('ag_1', 'foreman', 'fl_1', 1);
             INSERT INTO conversations (id, place, channel, created_at) VALUES (1, '/work/repo', 'general', 1);
             INSERT INTO posts (id, conversation_id, author_kind, at, text, key) VALUES (2, 1, 'human', 3, 'blue', 'k');
             INSERT INTO posts (id, conversation_id, author_kind, author_agent, at, text, asks, answered_by)
             VALUES (1, 1, 'agent', 'ag_1', 2, 'which colour?', 1, 2);
             INSERT INTO deliveries (post_id, agent_id, news) VALUES (2, 'ag_1', 'message');",
        )
        .expect("what it had");
        migrate(&mut db).expect("upgrade");

        let one = |sql: &str| db.query_row(sql, [], |r| r.get::<_, String>(0));
        let posts = "SELECT group_concat(concat_ws(' ', id, author_kind, author_agent, at, text, key), '; ' ORDER BY id)
                     FROM posts";
        assert_eq!(
            one(posts).expect("the posts"),
            "1 agent ag_1 2 which colour?; 2 human 3 blue k"
        );
        let columns = one("SELECT group_concat(name) FROM pragma_table_info('posts')");
        assert_eq!(
            columns.expect("the columns"),
            "id,conversation_id,author_kind,author_agent,at,text,change,key,number"
        );
        assert_eq!(one("PRAGMA integrity_check").expect("a check"), "ok");
        let broken = "SELECT COUNT(*) FROM pragma_foreign_key_check";
        assert_eq!(db.query_row(broken, [], |r| r.get(0)), Ok(0_i64));
        // The other checks of the table still hold.
        for wrong in [
            "INSERT INTO posts (conversation_id, author_kind, at, text, number) VALUES (1, 'agent', 1, 'x', 3)",
            "INSERT INTO posts (conversation_id, author_kind, at, text, number) VALUES (1, 'program', 1, '', 3)",
            "INSERT INTO posts (conversation_id, author_kind, at, text, number) VALUES (9, 'human', 1, 'x', 3)",
            "INSERT INTO posts (conversation_id, author_kind, at, text, key, number) VALUES (1, 'human', 1, 'x', 'k', 3)",
            "INSERT INTO posts (conversation_id, author_kind, at, text) VALUES (1, 'human', 1, 'x')",
            "INSERT INTO posts (conversation_id, author_kind, at, text, number) VALUES (1, 'human', 1, 'x', 2)",
        ] {
            assert!(db.execute(wrong, []).is_err(), "{wrong}");
        }
    }

    #[test]
    fn a_stop_that_an_older_server_left_is_under_way_still() {
        for shipped in [15, 16] {
            let mut db = Connection::open_in_memory().expect("open");
            db.pragma_update(None, "foreign_keys", true).expect("set");
            migrate_with(&mut db, &MIGRATIONS[..shipped]).expect("the older store");
            db.execute_batch(
                "INSERT INTO worksites (key, label, added_at) VALUES ('/work/repo', 'repo', 1);
                 INSERT INTO floors (id, worksite, created_at) VALUES ('fl_1', '/work/repo', 1);
                 INSERT INTO agents (id, kind, floor_id, created_at) VALUES ('ag_1', 'foreman', 'fl_1', 1);
                 INSERT INTO sessions (id, agent_id, engine, started_at, ended_at)
                 VALUES ('ss_1', 'ag_1', 'one', 1, 2), ('ss_2', 'ag_1', 'one', 3, NULL);",
            )
            .expect("what it had");
            if shipped == 16 {
                db.execute("UPDATE sessions SET stopping = 'runs ' || id", [])
                    .expect("a Stop");
            }
            migrate(&mut db).expect("upgrade");
            let asked = "SELECT group_concat(concat_ws(' ', agent_id, wish, runs)) FROM asked";
            let asked: Option<String> = db.query_row(asked, [], |r| r.get(0)).expect("asked");
            let expected = (shipped == 16).then_some("ag_1 stop runs ss_2");
            assert_eq!(asked.as_deref(), expected);
            let kept: i64 = db
                .query_row("SELECT COUNT(*) FROM sessions", [], |r| r.get(0))
                .expect("a count");
            assert_eq!(kept, 2);
        }
    }

    #[test]
    fn what_is_asked_of_an_agent_cannot_be_written_down_wrongly() {
        let mut db = Connection::open_in_memory().expect("open");
        db.pragma_update(None, "foreign_keys", true).expect("set");
        migrate(&mut db).expect("a store");
        db.execute_batch(
            "INSERT INTO worksites (key, label, added_at) VALUES ('/work/repo', 'repo', 1);
             INSERT INTO floors (id, worksite, created_at) VALUES ('fl_1', '/work/repo', 1);
             INSERT INTO jobs (id, floor_id, name, level, created_at, closed_at)
             VALUES ('jb_1', 'fl_1', 'open', 'default', 1, NULL), ('jb_2', 'fl_1', 'closed', 'default', 1, 2);
             INSERT INTO agents (id, kind, floor_id, job_id, created_at)
             VALUES ('ag_1', 'operator', 'fl_1', 'jb_1', 1), ('ag_2', 'operator', 'fl_1', 'jb_2', 1);
             INSERT INTO asked (agent_id, wish) VALUES ('ag_1', 'close');",
        )
        .expect("what it has");
        for wrong in [
            // Two at once, of a closed agent, of nobody, what nobody can ask for, and a Stop of nothing.
            "INSERT INTO asked (agent_id, wish) VALUES ('ag_1', 'restart')",
            "INSERT INTO asked (agent_id, wish) VALUES ('ag_2', 'close')",
            "INSERT INTO asked (agent_id, wish) VALUES ('ag_3', 'close')",
            "UPDATE asked SET wish = 'pause'",
            "UPDATE asked SET wish = 'stop'",
            // Closed while something is asked.
            "UPDATE jobs SET closed_at = 3 WHERE id = 'jb_1'",
            "UPDATE floors SET ended_at = 3",
        ] {
            assert!(db.execute(wrong, []).is_err(), "{wrong}");
        }
        db.execute_batch(
            "DELETE FROM asked; UPDATE jobs SET closed_at = 3; UPDATE floors SET ended_at = 3;",
        )
        .expect("closed once nothing is asked");
    }

    #[test]
    fn a_summary_in_parts_goes_and_its_channel_is_due_for_a_new_one() {
        let folder = std::env::temp_dir().join(format!("hopper-summaries-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let path = folder.join("hopper.db");
        let mut db = connect(&path).expect("open");
        migrate_with(&mut db, &MIGRATIONS[..18]).expect("the older store");
        db.execute_batch(
            "INSERT INTO worksites (key, label, added_at) VALUES ('/work/repo', 'repo', 1);
             INSERT INTO conversations (id, worksite, channel, created_at)
             VALUES (1, '/work/repo', 'general', 1), (2, '/work/repo', 'release', 1);
             WITH RECURSIVE n (i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 30)
             INSERT INTO posts (id, conversation_id, author_kind, at, text)
             SELECT i, 1 + i % 2, 'human', 1, 'hello' FROM n;
             INSERT INTO channel_summaries (conversation_id, through, as_of, context)
             VALUES (1, 30, 1, 'Tea.'), (2, 29, 1, 'Ship it.');
             INSERT INTO channel_summary_points (conversation_id, part, position, text, post_id)
             VALUES (1, 'waiting', 0, 'Which tea?', 2);",
        )
        .expect("what it had");
        drop(db);

        let store = crate::Store::open(&path).expect("upgrade");
        let mut written = Vec::new();
        while let crate::Summing::Now(due) = store
            .due_summary(&std::collections::HashMap::new(), i64::MAX)
            .expect("reads")
        {
            let id = due.conversation;
            let read = || store.channel_summary(&hopper_domain::Caller::Human, id);
            assert_eq!(read().expect("reads").summary, None);
            store.keep_summary(&due, "Tea.", 2).expect("kept");
            written.push(id);
        }
        assert_eq!(written, [1, 2]);
        drop(store);
        std::fs::remove_dir_all(&folder).expect("clean up");
    }

    /// What a query says, with a line for each row and each value as SQLite quotes it.
    fn rows(db: &Connection, table: &str, columns: &str) -> String {
        let quoted: Vec<String> = columns.split(", ").map(|c| format!("quote({c})")).collect();
        let line = quoted.join(" || ' ' || ");
        let all = format!(
            "SELECT COALESCE(group_concat({line}, char(10) ORDER BY {line}), '') FROM {table}"
        );
        db.query_row(&all, [], |r| r.get(0)).expect(table)
    }

    #[test]
    fn notes_and_posts_keep_their_numbers_and_go_on_by_worksite() {
        let folder = std::env::temp_dir().join(format!("hopper-numbers-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let path = folder.join("hopper.db");
        let mut db = connect(&path).expect("open");
        migrate_with(&mut db, &MIGRATIONS[..20]).expect("the older store");
        let [floor, elsewhere] = [1, 2].map(hopper_domain::FloorId::mint);
        let [agent, other] = [1, 2].map(hopper_domain::AgentId::mint);
        // Two worksites that wrote by turns: the odd posts and notes are of the first, the even ones of the second.
        // The third has nothing yet.
        db.execute_batch(&format!(
            "INSERT INTO worksites (key, label, added_at)
             VALUES ('/work/a', 'a', 1), ('/work/b', 'b', 1), ('/work/c', 'c', 1);
             INSERT INTO floors (id, worksite, created_at) VALUES ('{floor}', '/work/a', 1), ('{elsewhere}', '/work/b', 1);
             INSERT INTO agents (id, kind, floor_id, created_at)
             VALUES ('{agent}', 'foreman', '{floor}', 1), ('{other}', 'foreman', '{elsewhere}', 1);
             INSERT INTO sessions (id, agent_id, engine, started_at) VALUES ('ss_1', '{agent}', 'one', 1);
             INSERT INTO conversations (id, worksite, channel, created_at)
             VALUES (1, '/work/b', 'general', 1), (2, '/work/a', 'general', 1), (3, '/work/a', 'more', 1),
                    (4, '/work/c', 'general', 1);
             WITH RECURSIVE n (i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 12)
             INSERT INTO posts (id, conversation_id, author_kind, at, text, key)
             SELECT i, CASE WHEN i % 2 = 0 THEN 1 WHEN i < 6 THEN 2 ELSE 3 END, 'human', i, 'post ' || i, 'k' || i FROM n;
             INSERT INTO deliveries (post_id, agent_id, mark) VALUES (11, '{agent}', 'm');
             INSERT INTO summaries (conversation_id, through, text, written_at) VALUES (2, 3, 'Tea (post 3).', 9);
             WITH RECURSIVE n (i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 5)
             INSERT INTO scratchpad_entries (id, worksite, floor_id, text, evidence, standing_rule, at, struck_at, struck_reason, key)
             SELECT i, iif(i % 2, '/work/a', '/work/b'), iif(i % 2, '{floor}', '{elsewhere}'), 'note ' || i, 'said', i = 1, i,
                    iif(i = 3, 9, NULL), iif(i = 3, 'done', NULL), 'n' || i FROM n;"
        ))
        .expect("what it had");
        let posts = "id, conversation_id, author_kind, author_agent, at, text, change, key";
        let note =
            "worksite, floor_id, text, evidence, standing_rule, at, struck_at, struck_reason, key";
        let same = [
            ("posts", posts),
            ("worksites", "key, label, store, last_ticket, added_at"),
            ("conversations", "id, worksite, channel, read_through"),
            ("deliveries", "post_id, agent_id, mark, taken_at"),
            ("summaries", "conversation_id, through, text, written_at"),
            ("sessions", "id, agent_id, ended_at"),
            ("scratchpad_entries", note),
        ];
        let read = |db: &Connection| same.map(|(table, columns)| rows(db, table, columns));
        let (before, notes) = (read(&db), rows(&db, "scratchpad_entries", "id, text"));
        migrate(&mut db).expect("upgrade");
        assert_eq!(read(&db), before);
        assert_eq!(rows(&db, "scratchpad_entries", "number, text"), notes);
        let last = rows(&db, "worksites", "key, last_post");
        assert_eq!(last, "'/work/a' 11\n'/work/b' 12\n'/work/c' 0");
        assert_eq!(
            rows(&db, "pragma_foreign_key_check", "\"table\"").as_str(),
            ""
        );
        drop(db);

        // What an agent quoted before the upgrade opens the same post for it now, and none of another worksite.
        let store = crate::Store::open(&path).expect("open");
        let foreman = |agent: &hopper_domain::AgentId, floor: &hopper_domain::FloorId| {
            hopper_domain::Caller::Foreman {
                agent: agent.clone(),
                floor: floor.clone(),
            }
        };
        let [a, b] = ["/work/a", "/work/b"]
            .map(|raw| hopper_domain::WorksiteKey::parse(raw).expect("a worksite"));
        for number in 1..=12 {
            let (here, there) = (
                store.post(&foreman(&agent, &floor), &a, number),
                store.post(&foreman(&other, &elsewhere), &b, number),
            );
            let (found, none) = if number % 2 == 1 {
                (here, there)
            } else {
                (there, here)
            };
            assert_eq!(found.expect("the post").text, format!("post {number}"));
            assert!(none.is_err(), "{number}");
        }
        drop(store);
        std::fs::remove_dir_all(&folder).expect("clean up");
    }

    #[test]
    fn only_a_store_that_was_served_before_owes_the_settings_its_engines() {
        let before = MIGRATIONS
            .iter()
            .position(|sql| sql.contains("CREATE TABLE unwritten_engines"))
            .expect("the migration");
        let folder = std::env::temp_dir().join(format!("hopper-engines-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let open = |name: &str, brought_to: usize, sql: &str| {
            let path = folder.join(name);
            let mut db = connect(&path).expect("open");
            migrate_with(&mut db, &MIGRATIONS[..brought_to]).expect("older");
            db.execute_batch(sql).expect("what it had");
            drop(db);
            crate::Store::open(&path).expect("upgrade")
        };
        let key = "INSERT INTO tokens (id, hash, kind, created_at) VALUES ('tk_1', 'h', 'key', 1)";
        assert_eq!(open("new", 0, "").has_unwritten_engines(), Ok(false));
        // A new store whose first start was cut off part of the way.
        assert_eq!(open("cut", 3, "").has_unwritten_engines(), Ok(false));

        // `hopper restore` takes every token out, and may be followed by an upgrade before any start.
        let cut = "INSERT INTO meta (key, value) VALUES ('changes_pruned_through', '7')";
        assert_eq!(
            open("restored", before, cut).has_unwritten_engines(),
            Ok(true)
        );
        let served = open("served", before, key);
        assert_eq!(served.has_unwritten_engines(), Ok(true));
        drop(served);
        // It is owed until somebody says that the settings have it.
        let again = crate::Store::open(&folder.join("served")).expect("open");
        assert_eq!(again.has_unwritten_engines(), Ok(true));
        again.engines_are_written().expect("writes");
        assert_eq!(again.has_unwritten_engines(), Ok(false));
        drop(again);
        std::fs::remove_dir_all(&folder).expect("clean up");
    }

    #[test]
    fn a_failed_upgrade_changes_nothing() {
        let mut db = Connection::open_in_memory().expect("open");
        migrate_with(&mut db, &[ONE]).expect("one");
        let bad = "UPDATE a SET x = 9; CREATE TABLE a (x INTEGER);";
        assert!(migrate_with(&mut db, &[ONE, bad]).is_err());
        assert_eq!(schema_of(&db), Ok(1));
        let x: i64 = db
            .query_row("SELECT x FROM a", [], |r| r.get(0))
            .expect("x");
        assert_eq!(x, 1);
    }

    #[test]
    fn newer_stores_and_other_databases_are_refused() {
        let mut db = Connection::open_in_memory().expect("open");
        db.pragma_update(None, "user_version", 9).expect("set");
        let refused = migrate_with(&mut db, &[ONE]).expect_err("newer");
        assert!(refused.to_string().contains("install a newer Hopper"));

        let mut other = Connection::open_in_memory().expect("open");
        other.execute_batch("CREATE TABLE b (x)").expect("create");
        assert!(migrate_with(&mut other, &[ONE]).is_err());
    }

    /// 0.6.0 had the first 25.
    #[test]
    fn the_channels_of_0_6_0_start_without_a_description() {
        let mut db = Connection::open_in_memory().expect("open");
        migrate_with(&mut db, &MIGRATIONS[..25]).expect("0.6.0");
        db.execute_batch(
            "INSERT INTO worksites (key, label, added_at) VALUES ('/work/repo', 'repo', 1);
             INSERT INTO conversations (worksite, channel, created_at) VALUES ('/work/repo', 'general', 1);",
        )
        .expect("insert");
        migrate_with(&mut db, MIGRATIONS).expect("after");
        let description: String = db
            .query_row("SELECT description FROM conversations", [], |r| r.get(0))
            .expect("the channel");
        assert_eq!(description, "");
    }

    /// Everything that 0.6.0 had is still there, and the first walkthrough finds its place.
    #[test]
    fn a_store_of_0_6_0_takes_walkthroughs_and_loses_nothing() {
        let mut db = Connection::open_in_memory().expect("open");
        db.pragma_update(None, "foreign_keys", true).expect("set");
        migrate_with(&mut db, &MIGRATIONS[..26]).expect("0.6.0");
        db.execute_batch(
            "INSERT INTO worksites (key, label, added_at, last_ticket, last_post) VALUES ('/work/repo', 'repo', 1, 1, 1);
             INSERT INTO floors (id, worksite, created_at) VALUES ('fl_1', '/work/repo', 1);
             INSERT INTO agents (id, kind, floor_id, created_at) VALUES ('ag_1', 'foreman', 'fl_1', 1);
             INSERT INTO tickets (worksite, number, title, body, state, author_kind, created_at, updated_at)
             VALUES ('/work/repo', 1, 'a ticket', 'Do it.', 'new', 'human', 1, 1);
             INSERT INTO conversations (worksite, ticket_id, created_at) VALUES ('/work/repo', 1, 1);
             INSERT INTO posts (conversation_id, author_kind, at, text, number) VALUES (1, 'human', 1, 'hello', 1);",
        )
        .expect("insert");
        let rows = |db: &Connection| -> Vec<String> {
            let all = "SELECT key || label || last_ticket || last_post FROM worksites UNION ALL
                 SELECT id || worksite FROM floors UNION ALL SELECT id || kind FROM agents UNION ALL
                 SELECT number || title || body || state FROM tickets UNION ALL
                 SELECT ticket_id || worksite FROM conversations UNION ALL SELECT number || text FROM posts";
            let mut query = db.prepare(all).expect("query");
            let rows = query.query_map([], |r| r.get(0)).expect("rows");
            rows.collect::<rusqlite::Result<_>>().expect("read")
        };
        let before = rows(&db);
        assert_eq!(before.len(), 6);
        migrate_with(&mut db, MIGRATIONS).expect("after");
        assert_eq!(rows(&db), before);
        db.execute_batch(
            "UPDATE worksites SET last_walkthrough = last_walkthrough + 1;
             INSERT INTO walkthroughs (worksite, number, ticket_id, author_agent, at, title, stops)
             SELECT key, last_walkthrough, 1, 'ag_1', 2, 'a title', '[]' FROM worksites;",
        )
        .expect("a walkthrough");
    }

    /// Every row that a store has, by its table.
    fn all_rows(db: &Connection, tables: &[String]) -> Vec<(String, Vec<String>)> {
        let of = |table: &String| {
            let columns: Vec<String> = db
                .prepare("SELECT name FROM pragma_table_info(?1) WHERE name <> 'last_text'")
                .and_then(|mut q| q.query_map([table], |r| r.get(0))?.collect())
                .expect("columns");
            let sql = format!("SELECT json_array({}) FROM {table}", columns.join(", "));
            let rows = db
                .prepare(&sql)
                .and_then(|mut q| q.query_map([], |r| r.get(0))?.collect())
                .expect("rows");
            (table.clone(), rows)
        };
        tables.iter().map(of).collect()
    }

    /// 0.7.0 had the first 28.
    #[test]
    fn a_store_of_0_7_0_takes_texts_and_loses_nothing() {
        let mut db = Connection::open_in_memory().expect("open");
        db.pragma_update(None, "foreign_keys", true).expect("set");
        migrate_with(&mut db, &MIGRATIONS[..28]).expect("0.7.0");
        db.execute_batch(
            "INSERT INTO worksites (key, label, added_at, last_ticket, last_post, last_walkthrough)
             VALUES ('/work/repo', 'repo', 1, 1, 1, 1);
             INSERT INTO floors (id, worksite, created_at) VALUES ('fl_1', '/work/repo', 1);
             INSERT INTO agents (id, kind, floor_id, created_at) VALUES ('ag_1', 'foreman', 'fl_1', 1);
             INSERT INTO tickets (worksite, number, title, body, state, author_kind, created_at, updated_at)
             VALUES ('/work/repo', 1, 'a ticket', 'Do it.', 'new', 'human', 1, 1);
             INSERT INTO conversations (worksite, ticket_id, created_at) VALUES ('/work/repo', 1, 1);
             INSERT INTO posts (conversation_id, author_kind, at, text, number)
             VALUES (1, 'human', 1, 'Comment 1 on W1.', 1);
             INSERT INTO walkthroughs (worksite, number, ticket_id, author_agent, at, title, stops, last_comment)
             VALUES ('/work/repo', 1, 1, 'ag_1', 2, 'a title', '[]', 1);
             INSERT INTO walkthrough_comments (walkthrough_id, number, author_kind, about, text, at, post_id)
             VALUES (1, 1, 'human', '{}', 'Why?', 3, 1);",
        )
        .expect("insert");
        let tables: Vec<String> = db
            .prepare(
                "SELECT name FROM sqlite_schema WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
            )
            .and_then(|mut q| q.query_map([], |r| r.get(0))?.collect())
            .expect("tables");
        let before = all_rows(&db, &tables);
        let filled = before.iter().filter(|(_, rows)| !rows.is_empty()).count();
        assert!(filled >= 8, "{before:?}");
        migrate_with(&mut db, MIGRATIONS).expect("after");
        assert_eq!(all_rows(&db, &tables), before);
        db.execute_batch(
            "UPDATE worksites SET last_text = last_text + 1;
             INSERT INTO outbox_texts (worksite, number, ticket_id, author_agent, at, standing)
             SELECT key, last_text, 1, 'ag_1', 2, '{}' FROM worksites;
             INSERT INTO outbox_versions (text_id, number, author_kind, author_agent, at, content)
             VALUES (1, 1, 'agent', 'ag_1', 2, '{}');",
        )
        .expect("a text");
        let number: i64 = db
            .query_row("SELECT number FROM outbox_texts", [], |r| r.get(0))
            .expect("the text");
        assert_eq!(number, 1);
        let about = |version: u32| {
            db.execute(
                "INSERT INTO outbox_comments (text_id, number, version, about, text, at)
                 VALUES (1, ?1, ?1, '{}', 'Why?', 3)",
                [version],
            )
        };
        about(9).expect_err("no such version");
        about(1).expect("a comment");
    }

    #[test]
    fn a_walkthrough_from_before_says_nothing_of_what_it_shows() {
        let mut db = Connection::open_in_memory().expect("open");
        migrate_with(&mut db, &MIGRATIONS[..27]).expect("before");
        db.execute_batch(
            "INSERT INTO worksites (key, label, added_at, last_ticket) VALUES ('/work/repo', 'repo', 1, 1);
             INSERT INTO floors (id, worksite, created_at) VALUES ('fl_1', '/work/repo', 1);
             INSERT INTO agents (id, kind, floor_id, created_at) VALUES ('ag_1', 'foreman', 'fl_1', 1);
             INSERT INTO tickets (worksite, number, title, body, state, author_kind, created_at, updated_at)
             VALUES ('/work/repo', 1, 'a ticket', 'Do it.', 'new', 'human', 1, 1);
             INSERT INTO walkthroughs (worksite, number, ticket_id, author_agent, at, title, stops)
             VALUES ('/work/repo', 1, 1, 'ag_1', 2, 'a title', '[{\"title\":\"One\",\"words\":\"\",\"show\":[]}]');",
        )
        .expect("insert");
        migrate_with(&mut db, MIGRATIONS).expect("after");
        let sql = "SELECT id, shows FROM walkthroughs";
        let kept: (i64, Option<String>) = db
            .query_row(sql, [], |r| Ok((r.get(0)?, r.get(1)?)))
            .expect("the walkthrough");
        assert_eq!(kept.1, None);
        // An import of it asks this.
        assert!(crate::walkthroughs::is_as_made(&db, kept.0).expect("read"));
    }
}
