use std::collections::HashMap;
use std::fs;
use std::path::Path;

use chrono::Utc;
use rusqlite::{params, Connection, Result as SqlResult};

use crate::models::{HistoryEntry, RecentQuery, UsageEntry};

pub struct Database {
    conn: Connection,
}

impl Database {
    pub fn open(dir: &Path) -> Result<Self, String> {
        fs::create_dir_all(dir).map_err(|e| format!("Could not create data directory: {e}"))?;
        let path = dir.join("flint.db");
        let conn = Connection::open(&path).map_err(|e| format!("Could not open database: {e}"))?;
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;")
            .map_err(|e| format!("Could not configure database: {e}"))?;
        let db = Self { conn };
        db.migrate().map_err(|e| format!("Database migration failed: {e}"))?;
        Ok(db)
    }

    fn migrate(&self) -> SqlResult<()> {
        self.conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS usage (
                item_id   TEXT PRIMARY KEY,
                count     INTEGER NOT NULL DEFAULT 0,
                last_used INTEGER NOT NULL DEFAULT 0,
                pinned    INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS queries (
                query     TEXT PRIMARY KEY,
                count     INTEGER NOT NULL DEFAULT 0,
                last_used INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS history (
                id         INTEGER PRIMARY KEY AUTOINCREMENT,
                query      TEXT NOT NULL,
                result_id  TEXT,
                action     TEXT,
                created_at INTEGER NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_history_created
                ON history(created_at DESC);

            CREATE TABLE IF NOT EXISTS clipboard (
                id         INTEGER PRIMARY KEY AUTOINCREMENT,
                text       TEXT NOT NULL UNIQUE,
                created_at INTEGER NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_clipboard_created
                ON clipboard(created_at DESC);

            CREATE TABLE IF NOT EXISTS notes (
                id         INTEGER PRIMARY KEY AUTOINCREMENT,
                text       TEXT NOT NULL,
                created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS snippets (
                id         INTEGER PRIMARY KEY AUTOINCREMENT,
                keyword    TEXT NOT NULL,
                text       TEXT NOT NULL,
                created_at INTEGER NOT NULL
            );

            CREATE UNIQUE INDEX IF NOT EXISTS idx_snippets_keyword
                ON snippets(keyword);

            CREATE TABLE IF NOT EXISTS reminders (
                id         INTEGER PRIMARY KEY AUTOINCREMENT,
                due        INTEGER NOT NULL,
                text       TEXT NOT NULL,
                created_at INTEGER NOT NULL
            );

            PRAGMA user_version = 2;
            "#,
        )
    }

    pub fn load_usage(&self) -> SqlResult<HashMap<String, UsageEntry>> {
        let mut statement = self.conn.prepare(
            "SELECT item_id, count, last_used, pinned FROM usage",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(UsageEntry {
                item_id: row.get(0)?,
                count: row.get::<_, i64>(1)? as u32,
                last_used: row.get(2)?,
                pinned: row.get::<_, i64>(3)? != 0,
            })
        })?;

        let mut map = HashMap::new();
        for row in rows {
            let entry = row?;
            map.insert(entry.item_id.clone(), entry);
        }
        Ok(map)
    }

    pub fn record_usage(&self, item_id: &str, query: &str) -> SqlResult<()> {
        let now = Utc::now().timestamp();
        self.conn.execute(
            r#"
            INSERT INTO usage (item_id, count, last_used, pinned)
            VALUES (?1, 1, ?2, 0)
            ON CONFLICT(item_id) DO UPDATE SET
                count = count + 1,
                last_used = excluded.last_used
            "#,
            params![item_id, now],
        )?;
        self.conn.execute(
            r#"
            INSERT INTO history (query, result_id, action, created_at)
            VALUES (?1, ?2, 'open', ?3)
            "#,
            params![query, item_id, now],
        )?;
        Ok(())
    }

    pub fn record_query(&self, query: &str) -> SqlResult<()> {
        if query.trim().is_empty() {
            return Ok(());
        }
        let now = Utc::now().timestamp();
        self.conn.execute(
            r#"
            INSERT INTO queries (query, count, last_used)
            VALUES (?1, 1, ?2)
            ON CONFLICT(query) DO UPDATE SET
                count = count + 1,
                last_used = excluded.last_used
            "#,
            params![query, now],
        )?;
        Ok(())
    }

    pub fn recent_queries(&self, limit: usize) -> SqlResult<Vec<RecentQuery>> {
        let mut statement = self.conn.prepare(
            "SELECT query, count, last_used FROM queries ORDER BY last_used DESC LIMIT ?1",
        )?;
        let rows = statement.query_map(params![limit as i64], |row| {
            Ok(RecentQuery {
                query: row.get(0)?,
                count: row.get::<_, i64>(1)? as u32,
                last_used: row.get(2)?,
            })
        })?;
        rows.collect()
    }

    pub fn recent_history(&self, limit: usize) -> SqlResult<Vec<HistoryEntry>> {
        let mut statement = self.conn.prepare(
            "SELECT id, query, result_id, action, created_at FROM history ORDER BY created_at DESC LIMIT ?1",
        )?;
        let rows = statement.query_map(params![limit as i64], |row| {
            Ok(HistoryEntry {
                id: row.get(0)?,
                query: row.get(1)?,
                result_id: row.get(2)?,
                action: row.get(3)?,
                created_at: row.get(4)?,
            })
        })?;
        rows.collect()
    }

    pub fn clear_history(&self) -> SqlResult<()> {
        self.conn.execute("DELETE FROM history", [])?;
        self.conn.execute("DELETE FROM queries", [])?;
        Ok(())
    }

    pub fn set_pinned(&self, item_id: &str, pinned: bool) -> SqlResult<()> {
        let now = Utc::now().timestamp();
        self.conn.execute(
            r#"
            INSERT INTO usage (item_id, count, last_used, pinned)
            VALUES (?1, 0, ?2, ?3)
            ON CONFLICT(item_id) DO UPDATE SET pinned = excluded.pinned
            "#,
            params![item_id, now, pinned as i64],
        )?;
        Ok(())
    }

    pub fn reset_usage(&self) -> SqlResult<()> {
        self.conn.execute("DELETE FROM usage", [])?;
        Ok(())
    }

    pub fn prune_history(&self, retention_days: u32) -> SqlResult<()> {
        if retention_days == 0 {
            return Ok(());
        }
        let cutoff = Utc::now().timestamp() - (retention_days as i64 * 86_400);
        self.conn
            .execute("DELETE FROM history WHERE created_at < ?1", params![cutoff])?;
        self.conn
            .execute("DELETE FROM queries WHERE last_used < ?1", params![cutoff])?;
        Ok(())
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ClipRow {
    pub id: i64,
    pub text: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct NoteRow {
    pub id: i64,
    pub text: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SnippetRow {
    pub id: i64,
    pub keyword: String,
    pub text: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ReminderRow {
    pub id: i64,
    pub due: i64,
    pub text: String,
}

impl Database {
    pub fn load_clipboard(&self, limit: usize) -> SqlResult<Vec<ClipRow>> {
        let mut statement = self.conn.prepare(
            "SELECT id, text, created_at FROM clipboard ORDER BY created_at DESC LIMIT ?1",
        )?;
        let rows = statement
            .query_map(params![limit as i64], |row| {
                Ok(ClipRow {
                    id: row.get(0)?,
                    text: row.get(1)?,
                    created_at: row.get(2)?,
                })
            })?
            .collect::<SqlResult<Vec<_>>>()?;
        Ok(rows)
    }

    /// Returns true when the text was new (the caller uses this to decide
    /// whether anything changed).
    pub fn push_clipboard(&self, text: &str, max: usize) -> SqlResult<bool> {
        let changed = self.conn.execute(
            "INSERT OR IGNORE INTO clipboard (text, created_at) VALUES (?1, ?2)",
            params![text, Utc::now().timestamp()],
        )?;
        self.conn.execute(
            "DELETE FROM clipboard WHERE id NOT IN (
                SELECT id FROM clipboard ORDER BY created_at DESC LIMIT ?1
            )",
            params![max as i64],
        )?;
        Ok(changed > 0)
    }

    pub fn delete_clipboard(&self, id: i64) -> SqlResult<()> {
        self.conn
            .execute("DELETE FROM clipboard WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn clear_clipboard(&self) -> SqlResult<()> {
        self.conn.execute("DELETE FROM clipboard", [])?;
        Ok(())
    }

    pub fn load_notes(&self) -> SqlResult<Vec<NoteRow>> {
        let mut statement = self
            .conn
            .prepare("SELECT id, text, created_at FROM notes ORDER BY id DESC")?;
        let rows = statement
            .query_map([], |row| {
                Ok(NoteRow {
                    id: row.get(0)?,
                    text: row.get(1)?,
                    created_at: row.get(2)?,
                })
            })?
            .collect::<SqlResult<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn add_note(&self, text: &str) -> SqlResult<i64> {
        self.conn.execute(
            "INSERT INTO notes (text, created_at) VALUES (?1, ?2)",
            params![text, Utc::now().timestamp()],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn delete_note(&self, id: i64) -> SqlResult<()> {
        self.conn
            .execute("DELETE FROM notes WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn load_snippets(&self) -> SqlResult<Vec<SnippetRow>> {
        let mut statement = self.conn.prepare(
            "SELECT id, keyword, text, created_at FROM snippets ORDER BY keyword ASC",
        )?;
        let rows = statement
            .query_map([], |row| {
                Ok(SnippetRow {
                    id: row.get(0)?,
                    keyword: row.get(1)?,
                    text: row.get(2)?,
                    created_at: row.get(3)?,
                })
            })?
            .collect::<SqlResult<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn save_snippet(&self, keyword: &str, text: &str) -> SqlResult<()> {
        self.conn.execute(
            "INSERT INTO snippets (keyword, text, created_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(keyword) DO UPDATE SET text = excluded.text, created_at = excluded.created_at",
            params![keyword, text, Utc::now().timestamp()],
        )?;
        Ok(())
    }

    pub fn delete_snippet(&self, id: i64) -> SqlResult<()> {
        self.conn
            .execute("DELETE FROM snippets WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn load_reminders(&self) -> SqlResult<Vec<ReminderRow>> {
        let mut statement = self
            .conn
            .prepare("SELECT id, due, text FROM reminders ORDER BY due ASC")?;
        let rows = statement
            .query_map([], |row| {
                Ok(ReminderRow {
                    id: row.get(0)?,
                    due: row.get(1)?,
                    text: row.get(2)?,
                })
            })?
            .collect::<SqlResult<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn add_reminder(&self, due: i64, text: &str) -> SqlResult<i64> {
        self.conn.execute(
            "INSERT INTO reminders (due, text, created_at) VALUES (?1, ?2, ?3)",
            params![due, text, Utc::now().timestamp()],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn delete_reminder(&self, id: i64) -> SqlResult<()> {
        self.conn
            .execute("DELETE FROM reminders WHERE id = ?1", params![id])?;
        Ok(())
    }
}
