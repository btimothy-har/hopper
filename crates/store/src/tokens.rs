//! Credentials. A secret is drawn by the caller and given out once. Only its hash is kept.

use crate::{Result, Store, fleet, stored, unreadable};
use hopper_domain::sign_in::{
    AfterWrongTry, CODE_LIFE, SignInCode, after_wrong_try, code_does_not_work,
};
use hopper_domain::{Caller, Refusal, SessionId, TokenId};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use sha2::{Digest, Sha256};

/// How long a sign-in link works.
pub const LINK_LIFE: i64 = 10 * 60 * 1000;
/// How long a browser stays signed in.
pub const BROWSER_LIFE: i64 = 90 * 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    /// The person's own, from a file that only they can read.
    Key,
    /// A signed-in browser.
    Browser,
    /// One run of an agent.
    Session(SessionId),
}

/// Whose request this is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Credential {
    pub token: TokenId,
    pub kind: TokenKind,
    pub caller: Caller,
}

/// A secret to hand out, with the id that names it in the log.
pub struct NewToken<'a> {
    pub id: TokenId,
    pub secret: &'a str,
}

fn hash(secret: &str) -> String {
    Sha256::digest(secret.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The key of a write that a tool call asked for. The same call of the same session always has the same one.
pub fn call_key(session: &SessionId, call: &str) -> String {
    hash(&format!("{session} {call}"))
}

pub(crate) fn insert(
    tx: &Transaction<'_>,
    token: &NewToken<'_>,
    kind: &str,
    session: Option<&SessionId>,
    now: i64,
    expires_at: Option<i64>,
) -> Result<()> {
    tx.execute(
        "INSERT INTO tokens (id, hash, kind, session_id, created_at, expires_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            token.id.as_str(),
            hash(token.secret),
            kind,
            session.map(SessionId::as_str),
            now,
            expires_at
        ],
    )?;
    Ok(())
}

impl Store {
    /// Makes this the person's only key. When it differs from the last one, everything the old key signed in ends too,
    /// so replacing the file is how a person locks everybody out.
    pub fn set_key(&self, key: &NewToken<'_>, now: i64) -> Result<()> {
        self.write(|tx| {
            let known: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM tokens WHERE kind = 'key' AND hash = ?1 AND ended_at IS NULL)",
                [hash(key.secret)],
                |r| r.get(0),
            )?;
            if known {
                return Ok(());
            }
            tx.execute("DELETE FROM tokens WHERE kind IN ('key', 'link', 'browser')", [])?;
            insert(tx, key, "key", None, now, None)
        })
    }

    /// Keeps a sign-in link and answers with when it stops working.
    pub fn add_link(&self, link: &NewToken<'_>, now: i64) -> Result<()> {
        self.write(|tx| insert(tx, link, "link", None, now, Some(now + LINK_LIFE)))
    }

    /// Uses a link up and signs a browser in. Refused when the link is unknown, used or too old.
    pub fn use_link(&self, link: &str, browser: &NewToken<'_>, now: i64) -> Result<()> {
        self.write(|tx| {
            if use_up(tx, "hash", &hash(link), browser, now)? {
                return Ok(());
            }
            let why = "that link was used already or is too old: make a new one";
            Err(Refusal::forbidden(why).into())
        })
    }

    /// Opens a code in the place of the last one, which ends. `link` is the link that the code stands for. Nobody is
    /// given its secret.
    pub fn add_code(&self, link: &NewToken<'_>, code: &SignInCode, now: i64) -> Result<()> {
        self.write(|tx| {
            end_code(tx)?;
            insert(tx, link, "link", None, now, Some(now + CODE_LIFE))?;
            tx.execute(
                "INSERT INTO sign_in_code (only, link_id, hash) VALUES (1, ?1, ?2)",
                params![link.id.as_str(), hash(code.as_str())],
            )?;
            Ok(())
        })
    }

    /// Uses the open code up and signs a browser in. A wrong try is counted, and the last one ends the code.
    pub fn use_code(&self, code: &SignInCode, browser: &NewToken<'_>, now: i64) -> Result<()> {
        // The refusal comes after the write: inside it, the count would be rolled back.
        let is_right = self.write(|tx| {
            let open: Option<(String, String, u32)> = tx
                .query_row(
                    "SELECT c.link_id, c.hash, c.wrong_tries
                     FROM sign_in_code c JOIN tokens t ON t.id = c.link_id
                     WHERE t.ended_at IS NULL AND t.expires_at > ?1",
                    [now],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?;
            let Some((link, right, wrong_tries)) = open else {
                return Ok(false);
            };
            if hash(code.as_str()) == right {
                return use_up(tx, "id", &link, browser, now);
            }
            match after_wrong_try(wrong_tries) {
                AfterWrongTry::Open(wrong) => {
                    tx.execute("UPDATE sign_in_code SET wrong_tries = ?1", [wrong])?;
                }
                AfterWrongTry::Ended => end_code(tx)?,
            }
            Ok(false)
        })?;
        if is_right {
            Ok(())
        } else {
            Err(code_does_not_work().into())
        }
    }

    /// Whose secret this is. `None` when it is unknown, ended or too old, or when its agent's work was closed.
    pub fn identify(&self, secret: &str, now: i64) -> Result<Option<Credential>> {
        self.read(|db| credential(db, "hash", &hash(secret), now))
    }

    /// Whether a credential given out before still counts.
    pub fn still_valid(&self, token: &TokenId, now: i64) -> Result<bool> {
        self.read(|db| Ok(credential(db, "id", token.as_str(), now)?.is_some()))
    }

    pub fn end_token(&self, token: &TokenId, now: i64) -> Result<()> {
        self.write(|tx| {
            tx.execute(
                "UPDATE tokens SET ended_at = ?2 WHERE id = ?1 AND ended_at IS NULL",
                params![token.as_str(), now],
            )?;
            Ok(())
        })
    }

    /// Forgets credentials that no longer count.
    pub fn prune_tokens(&self, now: i64) -> Result<()> {
        self.write(|tx| {
            tx.execute(
                "DELETE FROM tokens WHERE ended_at IS NOT NULL OR expires_at <= ?1",
                [now],
            )?;
            Ok(())
        })
    }
}

/// Uses a link up, by its secret's hash or by its id, and signs a browser in. Answers whether the link still worked.
fn use_up(
    tx: &Transaction<'_>,
    by: &str,
    value: &str,
    browser: &NewToken<'_>,
    now: i64,
) -> Result<bool> {
    let used = tx.execute(
        &format!(
            "UPDATE tokens SET ended_at = ?2
             WHERE {by} = ?1 AND kind = 'link' AND ended_at IS NULL AND expires_at > ?2"
        ),
        params![value, now],
    )?;
    if used == 0 {
        return Ok(false);
    }
    insert(tx, browser, "browser", None, now, Some(now + BROWSER_LIFE))?;
    Ok(true)
}

/// Removes the link that the code stands for, and the code with it.
fn end_code(tx: &Transaction<'_>) -> Result<()> {
    tx.execute(
        "DELETE FROM tokens WHERE id IN (SELECT link_id FROM sign_in_code)",
        [],
    )?;
    Ok(())
}

fn credential(db: &Connection, by: &str, value: &str, now: i64) -> Result<Option<Credential>> {
    type Raw = (String, String, Option<String>, Option<String>);
    let found: Option<Raw> = db
        .prepare_cached(&format!(
            "SELECT t.id, t.kind, s.id, s.agent_id FROM tokens t LEFT JOIN sessions s ON s.id = t.session_id
             WHERE t.{by} = ?1 AND t.kind <> 'link' AND t.ended_at IS NULL
               AND (t.expires_at IS NULL OR t.expires_at > ?2)"
        ))?
        .query_row(params![value, now], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .optional()?;
    let Some((id, kind, session, agent)) = found else {
        return Ok(None);
    };
    let (kind, caller) = match (kind.as_str(), session, agent) {
        ("key", None, None) => (TokenKind::Key, Caller::Human),
        ("browser", None, None) => (TokenKind::Browser, Caller::Human),
        ("session", Some(session), Some(agent)) => {
            let agent = stored::agent_id(&agent)?;
            match fleet::caller(db, &agent) {
                Ok(caller) => {
                    let session = stored::session_id(&session)?;
                    (TokenKind::Session(session), caller)
                }
                Err(crate::StoreError::Refused(_)) => return Ok(None),
                Err(broken) => return Err(broken),
            }
        }
        _ => return Err(unreadable("a credential")),
    };
    Ok(Some(Credential {
        token: TokenId::parse(&id).map_err(|_| unreadable("a credential"))?,
        kind,
        caller,
    }))
}
