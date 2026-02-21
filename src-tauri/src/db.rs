use rusqlite::{Connection, params};
use std::sync::Mutex;
use crate::models::{Content, ContentListResponse, ContentWithFeedbacks, Feedback};

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn new(app_dir: &std::path::Path) -> Result<Self, String> {
        std::fs::create_dir_all(app_dir).map_err(|e| e.to_string())?;
        let db_path = app_dir.join("seo_program.db");
        let conn = Connection::open(&db_path).map_err(|e| e.to_string())?;
        let db = Database {
            conn: Mutex::new(conn),
        };
        db.init_tables()?;
        db.migrate()?;
        Ok(db)
    }

    fn init_tables(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS contents (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                keyword TEXT NOT NULL,
                promotion TEXT,
                title TEXT NOT NULL,
                body TEXT NOT NULL,
                model TEXT NOT NULL DEFAULT 'gemini-2.0-flash',
                created_at DATETIME DEFAULT CURRENT_TIMESTAMP
            );
            CREATE TABLE IF NOT EXISTS feedbacks (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                content_id INTEGER NOT NULL REFERENCES contents(id),
                is_positive BOOLEAN NOT NULL,
                comment TEXT,
                created_at DATETIME DEFAULT CURRENT_TIMESTAMP
            );
            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );",
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn migrate(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        // Add promotion column if it doesn't exist (migration for existing DBs)
        let has_promotion: bool = conn
            .prepare("SELECT promotion FROM contents LIMIT 0")
            .is_ok();
        if !has_promotion {
            conn.execute_batch("ALTER TABLE contents ADD COLUMN promotion TEXT;")
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn insert_content(
        &self,
        keyword: &str,
        promotion: Option<&str>,
        title: &str,
        body: &str,
        model: &str,
    ) -> Result<Content, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO contents (keyword, promotion, title, body, model) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![keyword, promotion, title, body, model],
        )
        .map_err(|e| e.to_string())?;

        let id = conn.last_insert_rowid();
        let mut stmt = conn
            .prepare("SELECT id, keyword, promotion, title, body, model, created_at FROM contents WHERE id = ?1")
            .map_err(|e| e.to_string())?;

        stmt.query_row(params![id], |row| {
            Ok(Content {
                id: row.get(0)?,
                keyword: row.get(1)?,
                promotion: row.get(2)?,
                title: row.get(3)?,
                body: row.get(4)?,
                model: row.get(5)?,
                created_at: row.get(6)?,
            })
        })
        .map_err(|e| e.to_string())
    }

    pub fn list_contents(&self, page: i64, limit: i64) -> Result<ContentListResponse, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let offset = (page - 1) * limit;

        let total: i64 = conn
            .query_row("SELECT COUNT(*) FROM contents", [], |row| row.get(0))
            .map_err(|e| e.to_string())?;

        let mut stmt = conn
            .prepare(
                "SELECT id, keyword, promotion, title, body, model, created_at FROM contents ORDER BY created_at DESC LIMIT ?1 OFFSET ?2",
            )
            .map_err(|e| e.to_string())?;

        let contents = stmt
            .query_map(params![limit, offset], |row| {
                Ok(Content {
                    id: row.get(0)?,
                    keyword: row.get(1)?,
                    promotion: row.get(2)?,
                    title: row.get(3)?,
                    body: row.get(4)?,
                    model: row.get(5)?,
                    created_at: row.get(6)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;

        Ok(ContentListResponse {
            contents,
            total,
            page,
            limit,
        })
    }

    pub fn get_content(&self, id: i64) -> Result<ContentWithFeedbacks, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;

        let content = conn
            .query_row(
                "SELECT id, keyword, promotion, title, body, model, created_at FROM contents WHERE id = ?1",
                params![id],
                |row| {
                    Ok(Content {
                        id: row.get(0)?,
                        keyword: row.get(1)?,
                        promotion: row.get(2)?,
                        title: row.get(3)?,
                        body: row.get(4)?,
                        model: row.get(5)?,
                        created_at: row.get(6)?,
                    })
                },
            )
            .map_err(|e| e.to_string())?;

        let mut stmt = conn
            .prepare(
                "SELECT id, content_id, is_positive, comment, created_at FROM feedbacks WHERE content_id = ?1 ORDER BY created_at DESC",
            )
            .map_err(|e| e.to_string())?;

        let feedbacks = stmt
            .query_map(params![id], |row| {
                Ok(Feedback {
                    id: row.get(0)?,
                    content_id: row.get(1)?,
                    is_positive: row.get(2)?,
                    comment: row.get(3)?,
                    created_at: row.get(4)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;

        Ok(ContentWithFeedbacks { content, feedbacks })
    }

    pub fn add_feedback(
        &self,
        content_id: i64,
        is_positive: bool,
        comment: Option<String>,
    ) -> Result<Feedback, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO feedbacks (content_id, is_positive, comment) VALUES (?1, ?2, ?3)",
            params![content_id, is_positive, comment],
        )
        .map_err(|e| e.to_string())?;

        let id = conn.last_insert_rowid();
        conn.query_row(
            "SELECT id, content_id, is_positive, comment, created_at FROM feedbacks WHERE id = ?1",
            params![id],
            |row| {
                Ok(Feedback {
                    id: row.get(0)?,
                    content_id: row.get(1)?,
                    is_positive: row.get(2)?,
                    comment: row.get(3)?,
                    created_at: row.get(4)?,
                })
            },
        )
        .map_err(|e| e.to_string())
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)",
            params![key, value],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_setting(&self, key: &str) -> Result<Option<String>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let result = conn.query_row(
            "SELECT value FROM settings WHERE key = ?1",
            params![key],
            |row| row.get(0),
        );
        match result {
            Ok(value) => Ok(Some(value)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }

    pub fn get_feedback_for_keyword(&self, keyword: &str, limit: i64) -> Result<Vec<(bool, Option<String>)>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT f.is_positive, f.comment
                 FROM feedbacks f
                 JOIN contents c ON f.content_id = c.id
                 WHERE LOWER(c.keyword) = LOWER(?1)
                 ORDER BY
                   CASE WHEN f.comment IS NOT NULL AND f.comment != '' THEN 0 ELSE 1 END,
                   CASE WHEN f.is_positive = 0 THEN 0 ELSE 1 END,
                   f.created_at DESC
                 LIMIT ?2",
            )
            .map_err(|e| e.to_string())?;

        let results = stmt
            .query_map(params![keyword, limit], |row| {
                Ok((row.get::<_, bool>(0)?, row.get::<_, Option<String>>(1)?))
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;

        Ok(results)
    }

    pub fn get_feedback_for_other_keywords(&self, keyword: &str, limit: i64) -> Result<Vec<(bool, Option<String>)>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT f.is_positive, f.comment
                 FROM feedbacks f
                 JOIN contents c ON f.content_id = c.id
                 WHERE LOWER(c.keyword) != LOWER(?1)
                   AND f.comment IS NOT NULL AND f.comment != ''
                 ORDER BY
                   CASE WHEN f.is_positive = 0 THEN 0 ELSE 1 END,
                   f.created_at DESC
                 LIMIT ?2",
            )
            .map_err(|e| e.to_string())?;

        let results = stmt
            .query_map(params![keyword, limit], |row| {
                Ok((row.get::<_, bool>(0)?, row.get::<_, Option<String>>(1)?))
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;

        Ok(results)
    }

    pub fn delete_content(&self, id: i64) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM feedbacks WHERE content_id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM contents WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}
