//! Local database (SQLite, one file in the app's data folder) for dictation
//! history, the personal dictionary and snippets. Nothing here leaves the PC.

use anyhow::{Context, Result};
use parking_lot::Mutex;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Schema changes, applied in order. Never edit a shipped step; add a new one.
const MIGRATIONS: [&str; 1] = ["
    CREATE TABLE history (
        id         INTEGER PRIMARY KEY,
        created_at INTEGER NOT NULL,          -- Unix seconds
        app        TEXT NOT NULL DEFAULT '',  -- e.g. outlook.exe
        raw        TEXT NOT NULL,             -- what the speech model heard
        text       TEXT NOT NULL,             -- what was typed in
        audio_ms   INTEGER NOT NULL,
        total_ms   INTEGER NOT NULL,
        ai         INTEGER NOT NULL DEFAULT 0 -- 1 if the AI tidy-up changed it
    );
    CREATE INDEX history_created ON history(created_at);
    CREATE TABLE dictionary (
        id          INTEGER PRIMARY KEY,
        phrase      TEXT NOT NULL UNIQUE COLLATE NOCASE,
        sounds_like TEXT NOT NULL DEFAULT ''   -- comma-separated mis-hearings
    );
    CREATE TABLE snippets (
        id      INTEGER PRIMARY KEY,
        trigger TEXT NOT NULL UNIQUE COLLATE NOCASE,
        body    TEXT NOT NULL
    );
"];

#[derive(Debug, Clone, Serialize)]
pub struct HistoryItem {
    pub id: i64,
    pub created_at: i64,
    pub app: String,
    pub raw: String,
    pub text: String,
    pub audio_ms: i64,
    pub total_ms: i64,
    pub ai: bool,
}

#[derive(Debug, Clone)]
pub struct NewHistory<'a> {
    pub app: &'a str,
    pub raw: &'a str,
    pub text: &'a str,
    pub audio_ms: u64,
    pub total_ms: u64,
    pub ai: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DictionaryWord {
    pub id: i64,
    pub phrase: String,
    pub sounds_like: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Snippet {
    pub id: i64,
    pub trigger: String,
    pub body: String,
}

pub struct Store {
    conn: Mutex<Connection>,
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

impl Store {
    pub fn open(data_dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(data_dir)?;
        let conn = Connection::open(data_dir.join("spenmanship.db")).context("Could not open the database")?;
        Self::init(conn)
    }

    /// A throwaway database, for tests.
    pub fn in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut conn: Connection) -> Result<Self> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        for (i, step) in MIGRATIONS.iter().enumerate().skip(version as usize) {
            let tx = conn.transaction()?;
            tx.execute_batch(step)?;
            tx.pragma_update(None, "user_version", i as i64 + 1)?;
            tx.commit()?;
        }
        Ok(Self { conn: Mutex::new(conn) })
    }

    // ---- History -------------------------------------------------------------

    pub fn add_history(&self, h: &NewHistory) -> Result<i64> {
        let c = self.conn.lock();
        c.execute(
            "INSERT INTO history (created_at, app, raw, text, audio_ms, total_ms, ai) VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![now(), h.app, h.raw, h.text, h.audio_ms as i64, h.total_ms as i64, h.ai],
        )?;
        Ok(c.last_insert_rowid())
    }

    /// Newest first. An empty query lists everything.
    pub fn search_history(&self, query: &str, limit: usize) -> Result<Vec<HistoryItem>> {
        let c = self.conn.lock();
        let pattern = format!("%{}%", query.trim().replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"));
        let mut stmt = c.prepare(
            "SELECT id, created_at, app, raw, text, audio_ms, total_ms, ai FROM history
             WHERE text LIKE ?1 ESCAPE '\\' OR raw LIKE ?1 ESCAPE '\\' OR app LIKE ?1 ESCAPE '\\'
             ORDER BY created_at DESC, id DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![pattern, limit as i64], |r| {
            Ok(HistoryItem {
                id: r.get(0)?,
                created_at: r.get(1)?,
                app: r.get(2)?,
                raw: r.get(3)?,
                text: r.get(4)?,
                audio_ms: r.get(5)?,
                total_ms: r.get(6)?,
                ai: r.get(7)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn history_item(&self, id: i64) -> Result<Option<HistoryItem>> {
        let c = self.conn.lock();
        let mut stmt =
            c.prepare("SELECT id, created_at, app, raw, text, audio_ms, total_ms, ai FROM history WHERE id = ?1")?;
        let mut rows = stmt.query_map([id], |r| {
            Ok(HistoryItem {
                id: r.get(0)?,
                created_at: r.get(1)?,
                app: r.get(2)?,
                raw: r.get(3)?,
                text: r.get(4)?,
                audio_ms: r.get(5)?,
                total_ms: r.get(6)?,
                ai: r.get(7)?,
            })
        })?;
        Ok(rows.next().transpose()?)
    }

    /// Save the user's corrected version of a dictation.
    pub fn update_history_text(&self, id: i64, text: &str) -> Result<()> {
        self.conn.lock().execute("UPDATE history SET text = ?2 WHERE id = ?1", params![id, text])?;
        Ok(())
    }

    /// Apps dictated into recently, most used first (for the Styles screen).
    pub fn recent_apps(&self, limit: usize) -> Result<Vec<String>> {
        let c = self.conn.lock();
        let mut stmt = c.prepare(
            "SELECT app FROM history WHERE app <> '' GROUP BY app ORDER BY COUNT(*) DESC, MAX(created_at) DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit as i64], |r| r.get(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn delete_history(&self, id: i64) -> Result<()> {
        self.conn.lock().execute("DELETE FROM history WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn clear_history(&self) -> Result<()> {
        self.conn.lock().execute("DELETE FROM history", [])?;
        Ok(())
    }

    /// Delete dictations older than `days` (0 deletes them all).
    pub fn prune_history(&self, days: Option<i64>) -> Result<usize> {
        let Some(days) = days else { return Ok(0) };
        let cutoff = now() - days * 86_400;
        let sql = if days == 0 { "DELETE FROM history" } else { "DELETE FROM history WHERE created_at < ?1" };
        let c = self.conn.lock();
        Ok(if days == 0 { c.execute(sql, [])? } else { c.execute(sql, [cutoff])? })
    }

    // ---- Dictionary ----------------------------------------------------------

    pub fn dictionary(&self) -> Result<Vec<DictionaryWord>> {
        let c = self.conn.lock();
        let mut stmt = c.prepare("SELECT id, phrase, sounds_like FROM dictionary ORDER BY phrase COLLATE NOCASE")?;
        let rows = stmt.query_map([], |r| Ok(DictionaryWord { id: r.get(0)?, phrase: r.get(1)?, sounds_like: r.get(2)? }))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Add a word, or update its "sounds like" if it's already there.
    pub fn add_word(&self, phrase: &str, sounds_like: &str) -> Result<()> {
        let (phrase, sounds_like) = (phrase.trim(), clean_list(sounds_like));
        anyhow::ensure!(!phrase.is_empty(), "Type a word or name first");
        self.conn.lock().execute(
            "INSERT INTO dictionary (phrase, sounds_like) VALUES (?1, ?2)
             ON CONFLICT(phrase) DO UPDATE SET phrase = excluded.phrase, sounds_like = excluded.sounds_like",
            params![phrase, sounds_like],
        )?;
        Ok(())
    }

    /// Add a word, or add to its "sounds like" list if it's already there
    /// (used when learning from corrections, so nothing the user typed is lost).
    pub fn learn_word(&self, phrase: &str, sounds_like: &str) -> Result<()> {
        let existing = self
            .dictionary()?
            .into_iter()
            .find(|w| w.phrase.eq_ignore_ascii_case(phrase.trim()))
            .map(|w| w.sounds_like)
            .unwrap_or_default();
        self.add_word(phrase, &crate::learn::merge_sounds_like(&existing, sounds_like))
    }

    pub fn delete_word(&self, id: i64) -> Result<()> {
        self.conn.lock().execute("DELETE FROM dictionary WHERE id = ?1", [id])?;
        Ok(())
    }

    // ---- Snippets ------------------------------------------------------------

    pub fn snippets(&self) -> Result<Vec<Snippet>> {
        let c = self.conn.lock();
        let mut stmt = c.prepare("SELECT id, trigger, body FROM snippets ORDER BY trigger COLLATE NOCASE")?;
        let rows = stmt.query_map([], |r| Ok(Snippet { id: r.get(0)?, trigger: r.get(1)?, body: r.get(2)? }))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn add_snippet(&self, trigger: &str, body: &str) -> Result<()> {
        let trigger = trigger.trim();
        anyhow::ensure!(!trigger.is_empty(), "Type what you'll say first");
        anyhow::ensure!(!body.trim().is_empty(), "Type the text it should put in");
        self.conn.lock().execute(
            "INSERT INTO snippets (trigger, body) VALUES (?1, ?2)
             ON CONFLICT(trigger) DO UPDATE SET trigger = excluded.trigger, body = excluded.body",
            params![trigger, body],
        )?;
        Ok(())
    }

    pub fn delete_snippet(&self, id: i64) -> Result<()> {
        self.conn.lock().execute("DELETE FROM snippets WHERE id = ?1", [id])?;
        Ok(())
    }
}

/// "shivawn,  shi von ," -> "shivawn, shi von"
fn clean_list(s: &str) -> String {
    s.split(',').map(str::trim).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(text: &str) -> NewHistory<'_> {
        NewHistory { app: "notepad.exe", raw: text, text, audio_ms: 1000, total_ms: 500, ai: false }
    }

    #[test]
    fn history_search_and_delete() {
        let s = Store::in_memory().unwrap();
        s.add_history(&entry("Meet on Tuesday")).unwrap();
        let id = s.add_history(&entry("100% sure about the budget")).unwrap();
        assert_eq!(s.search_history("", 10).unwrap().len(), 2);
        assert_eq!(s.search_history("tuesday", 10).unwrap()[0].text, "Meet on Tuesday");
        // % is matched literally, not as a wildcard.
        assert_eq!(s.search_history("100%", 10).unwrap().len(), 1);
        assert_eq!(s.search_history("notepad", 10).unwrap().len(), 2);
        assert_eq!(s.recent_apps(5).unwrap(), vec!["notepad.exe".to_string()]);
        s.delete_history(id).unwrap();
        assert_eq!(s.search_history("", 10).unwrap().len(), 1);
        s.prune_history(Some(0)).unwrap();
        assert!(s.search_history("", 10).unwrap().is_empty());
    }

    #[test]
    fn keeps_recent_history_when_pruning_by_age() {
        let s = Store::in_memory().unwrap();
        s.add_history(&entry("today")).unwrap();
        assert_eq!(s.prune_history(Some(30)).unwrap(), 0);
        assert_eq!(s.prune_history(None).unwrap(), 0);
        assert_eq!(s.search_history("", 10).unwrap().len(), 1);
    }

    #[test]
    fn dictionary_words_are_unique_ignoring_case() {
        let s = Store::in_memory().unwrap();
        s.add_word("Siobhan", " shivawn ,shi von, ").unwrap();
        s.add_word("siobhan", "shivon").unwrap();
        let words = s.dictionary().unwrap();
        assert_eq!(words.len(), 1);
        assert_eq!(words[0].phrase, "siobhan");
        assert_eq!(words[0].sounds_like, "shivon");
        assert!(s.add_word("  ", "").is_err());
    }

    #[test]
    fn learning_a_word_keeps_its_old_mishearings() {
        let s = Store::in_memory().unwrap();
        s.add_word("Siobhan", "shivawn").unwrap();
        s.learn_word("Siobhan", "chevorn").unwrap();
        s.learn_word("Niamh", "").unwrap();
        let words = s.dictionary().unwrap();
        assert_eq!(words[1].sounds_like, "shivawn, chevorn");
        assert_eq!(words[0].phrase, "Niamh");
    }

    #[test]
    fn corrected_history_is_saved() {
        let s = Store::in_memory().unwrap();
        let id = s.add_history(&entry("Ask chevorn")).unwrap();
        s.update_history_text(id, "Ask Siobhan").unwrap();
        assert_eq!(s.history_item(id).unwrap().unwrap().text, "Ask Siobhan");
        assert!(s.history_item(id + 1).unwrap().is_none());
    }

    #[test]
    fn snippets_add_update_delete() {
        let s = Store::in_memory().unwrap();
        s.add_snippet("my address", "1 High Street").unwrap();
        s.add_snippet("My Address", "2 High Street").unwrap();
        let all = s.snippets().unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].body, "2 High Street");
        s.delete_snippet(all[0].id).unwrap();
        assert!(s.snippets().unwrap().is_empty());
    }

    #[test]
    fn reopening_keeps_data() {
        let dir = std::env::temp_dir().join(format!("spen-store-{}", std::process::id()));
        {
            let s = Store::open(&dir).unwrap();
            s.add_word("Kubernetes", "").unwrap();
        }
        let s = Store::open(&dir).unwrap();
        assert_eq!(s.dictionary().unwrap().len(), 1);
        drop(s);
        let _ = std::fs::remove_dir_all(dir);
    }
}
