// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
// DSH-derived from DeepSeek Harness reference code; upstream Copyright (c) 2026 DeepSeek.
// See NOTICE, licenses/DSH-MIT.txt and licenses/DSH-BSD-3-Clause.txt.
//! Self-contained SQLite persistence for the cold retrieval domain
//! (`dao-memory-cold/src/sqlite-store.ts`).
//!
//! One connection owns three JSON-valued tables (`documents`, `reviews`,
//! `state`). Every read validates the stored record against the cold
//! contracts: unparsable or contract-violating rows fail loud with
//! `MEMORY_COLD_INDEX_CORRUPT` instead of silently shrinking results.

use std::fs;
use std::path::Path;

use rusqlite::{Connection, Error as SqliteError, OptionalExtension, params};

use super::contracts::{ColdDocument, ColdReview, ColdState};
use super::error::{ColdError, ColdResult};
use super::storage::ColdStorage;

/// Busy timeout for SQLite writes, in milliseconds.
pub const COLD_BUSY_TIMEOUT_MS: u64 = 5_000;
/// Memory-map ceiling for file databases.
pub const COLD_MMAP_BYTES: u64 = 256 * 1024 * 1024;

const SCHEMA: &str = "
  CREATE TABLE IF NOT EXISTS documents (key TEXT PRIMARY KEY, value TEXT NOT NULL);
  CREATE TABLE IF NOT EXISTS reviews (key TEXT PRIMARY KEY, value TEXT NOT NULL);
  CREATE TABLE IF NOT EXISTS state (key TEXT PRIMARY KEY, value TEXT NOT NULL);
";

/// Cold SQLite store backed by one connection.
#[derive(Debug)]
pub struct ColdSqliteStore {
    path: String,
    conn: Option<Connection>,
}

fn sqlite_error(context: &str, error: SqliteError) -> ColdError {
    ColdError::index_stale(format!("{context}: {error}"))
}

fn decode_document(key: &str, text: &str) -> ColdResult<ColdDocument> {
    let raw: serde_json::Value = serde_json::from_str(text).map_err(|error| {
        ColdError::index_corrupt(format!(
            "cold documents record '{key}' holds unparsable JSON: {error}"
        ))
    })?;
    ColdDocument::from_json(&raw).map_err(|error| {
        ColdError::index_corrupt(format!(
            "cold documents record '{key}' violates its contract: {error}"
        ))
    })
}

fn decode_review(key: &str, text: &str) -> ColdResult<ColdReview> {
    let raw: serde_json::Value = serde_json::from_str(text).map_err(|error| {
        ColdError::index_corrupt(format!(
            "cold reviews record '{key}' holds unparsable JSON: {error}"
        ))
    })?;
    ColdReview::from_json(&raw).map_err(|error| {
        ColdError::index_corrupt(format!(
            "cold reviews record '{key}' violates its contract: {error}"
        ))
    })
}

fn decode_state(key: &str, text: &str) -> ColdResult<ColdState> {
    let raw: serde_json::Value = serde_json::from_str(text).map_err(|error| {
        ColdError::index_corrupt(format!(
            "cold state record '{key}' holds unparsable JSON: {error}"
        ))
    })?;
    ColdState::from_json(&raw).map_err(|error| {
        ColdError::index_corrupt(format!(
            "cold state record '{key}' violates its contract: {error}"
        ))
    })
}

fn read_pair(row: (String, String)) -> (String, String) {
    row
}

impl ColdSqliteStore {
    /// Create a store handle for `path` (or `:memory:`); call [`ColdStorage::open`].
    pub fn new(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            conn: None,
        }
    }

    /// Database path this store was created with.
    pub fn path(&self) -> &str {
        &self.path
    }

    fn not_open(&self) -> ColdError {
        ColdError::index_stale(format!("cold sqlite store '{}' is not open", self.path))
    }

    fn connection(&self) -> ColdResult<&Connection> {
        self.conn.as_ref().ok_or_else(|| self.not_open())
    }

    fn connection_mut(&mut self) -> ColdResult<&mut Connection> {
        if self.conn.is_none() {
            return Err(self.not_open());
        }
        Ok(self.conn.as_mut().expect("checked above"))
    }

    fn query_document(&self, key: &str) -> ColdResult<Option<ColdDocument>> {
        let conn = self.connection()?;
        let mut stmt = conn
            .prepare("SELECT key, value FROM documents WHERE key = ?1")
            .map_err(|error| sqlite_error("query cold documents", error))?;
        let row: Option<(String, String)> = stmt
            .query_row(params![key], |row| Ok((row.get(0)?, row.get(1)?)))
            .optional()
            .map_err(|error| sqlite_error("query cold documents", error))?;
        match row.map(read_pair) {
            None => Ok(None),
            Some((key, value)) => decode_document(&key, &value).map(Some),
        }
    }

    fn query_review(&self, key: &str) -> ColdResult<Option<ColdReview>> {
        let conn = self.connection()?;
        let mut stmt = conn
            .prepare("SELECT key, value FROM reviews WHERE key = ?1")
            .map_err(|error| sqlite_error("query cold reviews", error))?;
        let row: Option<(String, String)> = stmt
            .query_row(params![key], |row| Ok((row.get(0)?, row.get(1)?)))
            .optional()
            .map_err(|error| sqlite_error("query cold reviews", error))?;
        match row.map(read_pair) {
            None => Ok(None),
            Some((key, value)) => decode_review(&key, &value).map(Some),
        }
    }

    fn query_state(&self, key: &str) -> ColdResult<Option<ColdState>> {
        let conn = self.connection()?;
        let mut stmt = conn
            .prepare("SELECT key, value FROM state WHERE key = ?1")
            .map_err(|error| sqlite_error("query cold state", error))?;
        let row: Option<(String, String)> = stmt
            .query_row(params![key], |row| Ok((row.get(0)?, row.get(1)?)))
            .optional()
            .map_err(|error| sqlite_error("query cold state", error))?;
        match row.map(read_pair) {
            None => Ok(None),
            Some((key, value)) => decode_state(&key, &value).map(Some),
        }
    }
}

impl ColdStorage for ColdSqliteStore {
    fn open(&mut self) -> ColdResult<()> {
        if self.conn.is_some() {
            return Ok(());
        }
        if self.path != ":memory:" {
            let path = Path::new(&self.path);
            let parent = path
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new("."));
            fs::create_dir_all(parent).map_err(|error| {
                ColdError::index_stale(format!(
                    "create cold store directory '{}': {error}",
                    parent.display()
                ))
            })?;
        }
        let conn = Connection::open(&self.path)
            .map_err(|error| sqlite_error("open cold sqlite store", error))?;
        let configured = (|| -> ColdResult<()> {
            if self.path != ":memory:" {
                conn.execute_batch(&format!(
                    "PRAGMA journal_mode = WAL; PRAGMA mmap_size = {COLD_MMAP_BYTES};"
                ))
                .map_err(|error| sqlite_error("configure cold sqlite store", error))?;
            }
            conn.execute_batch(&format!(
                "PRAGMA synchronous = NORMAL; PRAGMA busy_timeout = {COLD_BUSY_TIMEOUT_MS};"
            ))
            .map_err(|error| sqlite_error("configure cold sqlite store", error))?;
            conn.execute_batch(SCHEMA)
                .map_err(|error| sqlite_error("create cold tables", error))?;
            Ok(())
        })();
        if let Err(error) = configured {
            let _ = conn.close();
            return Err(error);
        }
        self.conn = Some(conn);
        Ok(())
    }

    fn close(&mut self) -> ColdResult<()> {
        let Some(conn) = self.conn.take() else {
            return Ok(());
        };
        conn.close()
            .map_err(|(_, error)| sqlite_error("close cold sqlite store", error))
    }

    fn document_get(&self, key: &str) -> ColdResult<Option<ColdDocument>> {
        self.query_document(key)
    }

    fn document_put(&mut self, key: &str, value: &ColdDocument) -> ColdResult<()> {
        let text = serde_json::to_string(&value.to_json())
            .map_err(|error| ColdError::index_stale(format!("serialize cold document: {error}")))?;
        let conn = self.connection_mut()?;
        conn.execute(
            "INSERT INTO documents (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, text],
        )
        .map_err(|error| sqlite_error("write cold documents", error))?;
        Ok(())
    }

    fn document_put_many(&mut self, entries: &[(String, ColdDocument)]) -> ColdResult<()> {
        if entries.is_empty() {
            return Ok(());
        }
        let conn = self.connection_mut()?;
        conn.execute_batch("BEGIN IMMEDIATE")
            .map_err(|error| sqlite_error("begin cold documents batch", error))?;
        let outcome = (|| -> ColdResult<()> {
            let mut stmt = conn
                .prepare(
                    "INSERT INTO documents (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                )
                .map_err(|error| sqlite_error("prepare cold documents upsert", error))?;
            for (key, value) in entries {
                let text = serde_json::to_string(&value.to_json()).map_err(|error| {
                    ColdError::index_stale(format!("serialize cold document: {error}"))
                })?;
                stmt.execute(params![key, text])
                    .map_err(|error| sqlite_error("write cold documents", error))?;
            }
            Ok(())
        })();
        match outcome {
            Ok(()) => {
                conn.execute_batch("COMMIT")
                    .map_err(|error| sqlite_error("commit cold documents batch", error))?;
                Ok(())
            }
            Err(error) => {
                let _ = conn.execute_batch("ROLLBACK");
                Err(error)
            }
        }
    }

    fn document_entries(&self) -> ColdResult<Vec<(String, ColdDocument)>> {
        let conn = self.connection()?;
        let mut stmt = conn
            .prepare("SELECT key, value FROM documents")
            .map_err(|error| sqlite_error("read cold documents", error))?;
        let rows = stmt
            .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
            .map_err(|error| sqlite_error("read cold documents", error))?;
        let mut out = Vec::new();
        for row in rows {
            let (key, value) = row.map_err(|error| sqlite_error("read cold documents", error))?;
            out.push((key.clone(), decode_document(&key, &value)?));
        }
        Ok(out)
    }

    fn document_scan(&self, visit: &mut dyn FnMut(&str, ColdDocument)) -> ColdResult<()> {
        let conn = self.connection()?;
        let mut stmt = conn
            .prepare("SELECT key, value FROM documents")
            .map_err(|error| sqlite_error("read cold documents", error))?;
        let rows = stmt
            .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
            .map_err(|error| sqlite_error("read cold documents", error))?;
        for row in rows {
            let (key, value) = row.map_err(|error| sqlite_error("read cold documents", error))?;
            let document = decode_document(&key, &value)?;
            visit(&key, document);
        }
        Ok(())
    }

    fn document_size(&self) -> ColdResult<usize> {
        let conn = self.connection()?;
        let count: Result<i64, SqliteError> = conn.query_row(
            "SELECT COUNT(*) FROM documents",
            [],
            |row| row.get::<_, i64>(0),
        );
        let count = count.map_err(|error| sqlite_error("count cold documents", error))?;
        usize::try_from(count)
            .map_err(|_| ColdError::index_corrupt("cold documents count row violates its contract"))
    }

    fn review_entries(&self) -> ColdResult<Vec<(String, ColdReview)>> {
        let conn = self.connection()?;
        let mut stmt = conn
            .prepare("SELECT key, value FROM reviews")
            .map_err(|error| sqlite_error("read cold reviews", error))?;
        let rows = stmt
            .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
            .map_err(|error| sqlite_error("read cold reviews", error))?;
        let mut out = Vec::new();
        for row in rows {
            let (key, value) = row.map_err(|error| sqlite_error("read cold reviews", error))?;
            out.push((key.clone(), decode_review(&key, &value)?));
        }
        Ok(out)
    }

    fn review_get(&self, key: &str) -> ColdResult<Option<ColdReview>> {
        self.query_review(key)
    }

    fn review_put(&mut self, key: &str, value: &ColdReview) -> ColdResult<()> {
        let text = serde_json::to_string(&value.to_json())
            .map_err(|error| ColdError::index_stale(format!("serialize cold review: {error}")))?;
        let conn = self.connection_mut()?;
        conn.execute(
            "INSERT INTO reviews (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, text],
        )
        .map_err(|error| sqlite_error("write cold reviews", error))?;
        Ok(())
    }

    fn state_get(&self, key: &str) -> ColdResult<Option<ColdState>> {
        self.query_state(key)
    }

    fn state_put(&mut self, key: &str, value: &ColdState) -> ColdResult<()> {
        let text = serde_json::to_string(&value.to_json())
            .map_err(|error| ColdError::index_stale(format!("serialize cold state: {error}")))?;
        let conn = self.connection_mut()?;
        conn.execute(
            "INSERT INTO state (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, text],
        )
        .map_err(|error| sqlite_error("write cold state", error))?;
        Ok(())
    }
}
