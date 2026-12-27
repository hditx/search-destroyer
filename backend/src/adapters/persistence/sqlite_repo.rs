use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{Row, SqlitePool};

use crate::domain::auth::{AuthUser, RefreshTokenRecord, UserRepository};
use crate::domain::error::DomainError;
use crate::domain::models::{
    LibraryEntry, NoteKind, Paper, PaperCollection, PaperContent, PaperFormat, PaperNote,
    PaperSummary, ReadingStatus, TopicAffinity,
};
use crate::domain::ports::{
    CollectionRepository, LibraryRepository, NoteRepository, TopicProfileRepository,
};

const DAILY_DECAY_FACTOR: f64 = 0.96;

#[derive(Clone)]
pub struct SqliteRepository {
    pool: SqlitePool,
}

impl SqliteRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn run_migrations(&self) -> Result<(), DomainError> {
        sqlx::migrate!("./migrations")
            .run(&self.pool)
            .await
            .map_err(|e| DomainError::Storage(format!("Migration failed: {e}")))
    }

    fn row_to_paper(row: &sqlx::sqlite::SqliteRow) -> Result<Paper, DomainError> {
        let authors_json: String = row.try_get("authors_json").map_err(map_sqlx_err)?;
        let topics_json: String = row.try_get("topics_json").map_err(map_sqlx_err)?;
        let format_str: String = row.try_get("format").map_err(map_sqlx_err)?;

        let authors: Vec<String> = serde_json::from_str(&authors_json).unwrap_or_default();
        let topics: Vec<String> = serde_json::from_str(&topics_json).unwrap_or_default();

        Ok(Paper {
            id: row.try_get("id").map_err(map_sqlx_err)?,
            doi: row.try_get("doi").map_err(map_sqlx_err)?,
            title: row.try_get("title").map_err(map_sqlx_err)?,
            authors,
            year: row.try_get("year").map_err(map_sqlx_err)?,
            published_date: row.try_get("published_date").map_err(map_sqlx_err)?,
            topic: row.try_get("topic").map_err(map_sqlx_err)?,
            topics,
            source: row.try_get("source").map_err(map_sqlx_err)?,
            format: PaperFormat::from_str_lossy(&format_str),
            citations: row.try_get("citations").map_err(map_sqlx_err)?,
            abstract_text: row.try_get("abstract_text").map_err(map_sqlx_err)?,
            oa_url: row.try_get("oa_url").map_err(map_sqlx_err)?,
            pdf_url: row.try_get("pdf_url").map_err(map_sqlx_err)?,
            landing_url: row.try_get("landing_url").map_err(map_sqlx_err)?,
            language: row.try_get("language").ok().flatten(),
            field_tag: row.try_get("field_tag").ok().flatten(),
            secondary_field_tag: row.try_get("secondary_field_tag").ok().flatten(),
        })
    }
}

fn map_sqlx_err(e: sqlx::Error) -> DomainError {
    DomainError::Storage(e.to_string())
}

#[async_trait]
impl LibraryRepository for SqliteRepository {
    async fn upsert_paper(&self, paper: &Paper) -> Result<(), DomainError> {
        let authors_json = serde_json::to_string(&paper.authors)
            .map_err(|e| DomainError::Storage(e.to_string()))?;
        let topics_json = serde_json::to_string(&paper.topics)
            .map_err(|e| DomainError::Storage(e.to_string()))?;
        let now = Utc::now().to_rfc3339();

        sqlx::query(
            r#"
            INSERT INTO papers (
                id, doi, title, authors_json, year, published_date, topic, topics_json,
                source, format, citations, abstract_text, oa_url, pdf_url, landing_url,
                language, field_tag, secondary_field_tag, cached_at
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(id) DO UPDATE SET
                doi = excluded.doi,
                title = excluded.title,
                authors_json = excluded.authors_json,
                year = excluded.year,
                published_date = excluded.published_date,
                topic = excluded.topic,
                topics_json = excluded.topics_json,
                source = excluded.source,
                format = excluded.format,
                citations = excluded.citations,
                abstract_text = COALESCE(excluded.abstract_text, papers.abstract_text),
                oa_url = COALESCE(excluded.oa_url, papers.oa_url),
                pdf_url = COALESCE(excluded.pdf_url, papers.pdf_url),
                landing_url = COALESCE(excluded.landing_url, papers.landing_url),
                language = COALESCE(excluded.language, papers.language),
                field_tag = COALESCE(excluded.field_tag, papers.field_tag),
                secondary_field_tag = COALESCE(excluded.secondary_field_tag, papers.secondary_field_tag),
                cached_at = excluded.cached_at
            "#,
        )
        .bind(&paper.id)
        .bind(&paper.doi)
        .bind(&paper.title)
        .bind(&authors_json)
        .bind(paper.year)
        .bind(&paper.published_date)
        .bind(&paper.topic)
        .bind(&topics_json)
        .bind(&paper.source)
        .bind(paper.format.as_str())
        .bind(paper.citations)
        .bind(&paper.abstract_text)
        .bind(&paper.oa_url)
        .bind(&paper.pdf_url)
        .bind(&paper.landing_url)
        .bind(&paper.language)
        .bind(&paper.field_tag)
        .bind(&paper.secondary_field_tag)
        .bind(&now)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx_err)?;

        Ok(())
    }

    async fn get_paper(&self, paper_id: &str) -> Result<Option<Paper>, DomainError> {
        let row = sqlx::query("SELECT * FROM papers WHERE id = ?")
            .bind(paper_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx_err)?;

        match row {
            Some(r) => Ok(Some(Self::row_to_paper(&r)?)),
            None => Ok(None),
        }
    }

    async fn list_library(
        &self,
        user_id: &str,
        status: Option<ReadingStatus>,
    ) -> Result<Vec<LibraryEntry>, DomainError> {
        let rows = if let Some(st) = status {
            sqlx::query(
                r#"
                SELECT
                    l.paper_id, l.status, l.progress_pct, l.current_page, l.total_pages, l.updated_at,
                    p.id, p.doi, p.title, p.authors_json, p.year, p.published_date, p.topic,
                    p.topics_json, p.source, p.format, p.citations, p.abstract_text,
                    p.oa_url, p.pdf_url, p.landing_url, p.language, p.field_tag, p.secondary_field_tag
                FROM user_library_entries l
                JOIN papers p ON p.id = l.paper_id
                WHERE l.user_id = ? AND l.status = ?
                ORDER BY l.updated_at DESC
                "#,
            )
            .bind(user_id)
            .bind(st.as_str())
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx_err)?
        } else {
            sqlx::query(
                r#"
                SELECT
                    l.paper_id, l.status, l.progress_pct, l.current_page, l.total_pages, l.updated_at,
                    p.id, p.doi, p.title, p.authors_json, p.year, p.published_date, p.topic,
                    p.topics_json, p.source, p.format, p.citations, p.abstract_text,
                    p.oa_url, p.pdf_url, p.landing_url, p.language, p.field_tag, p.secondary_field_tag
                FROM user_library_entries l
                JOIN papers p ON p.id = l.paper_id
                WHERE l.user_id = ?
                ORDER BY l.updated_at DESC
                "#,
            )
            .bind(user_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx_err)?
        };

        let mut entries = Vec::with_capacity(rows.len());
        for row in rows {
            let status_str: String = row.try_get("status").map_err(map_sqlx_err)?;
            let updated_str: String = row.try_get("updated_at").map_err(map_sqlx_err)?;
            let updated_at = DateTime::parse_from_rfc3339(&updated_str)
                .map(|dt| dt.with_timezone(&Utc))
                .unwrap_or_else(|_| Utc::now());

            let paper = Self::row_to_paper(&row)?;
            entries.push(LibraryEntry {
                paper_id: row.try_get("paper_id").map_err(map_sqlx_err)?,
                status: ReadingStatus::parse(&status_str).unwrap_or(ReadingStatus::ToRead),
                progress_pct: row.try_get("progress_pct").map_err(map_sqlx_err)?,
                current_page: row.try_get("current_page").map_err(map_sqlx_err)?,
                total_pages: row.try_get("total_pages").map_err(map_sqlx_err)?,
                updated_at,
                paper: Some(paper),
            });
        }

        Ok(entries)
    }

    async fn upsert_library_entry(
        &self,
        user_id: &str,
        paper_id: &str,
        status: ReadingStatus,
        progress_pct: i32,
        current_page: Option<i32>,
        total_pages: Option<i32>,
    ) -> Result<LibraryEntry, DomainError> {
        let now = Utc::now();
        let now_str = now.to_rfc3339();

        sqlx::query(
            r#"
            INSERT INTO user_library_entries (user_id, paper_id, status, progress_pct, current_page, total_pages, updated_at)
            VALUES (?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(user_id, paper_id) DO UPDATE SET
                status = excluded.status,
                progress_pct = excluded.progress_pct,
                current_page = COALESCE(excluded.current_page, user_library_entries.current_page),
                total_pages = COALESCE(excluded.total_pages, user_library_entries.total_pages),
                updated_at = excluded.updated_at
            "#,
        )
        .bind(user_id)
        .bind(paper_id)
        .bind(status.as_str())
        .bind(progress_pct)
        .bind(current_page)
        .bind(total_pages)
        .bind(&now_str)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx_err)?;

        let paper = self.get_paper(paper_id).await?;
        Ok(LibraryEntry {
            paper_id: paper_id.to_string(),
            status,
            progress_pct,
            current_page,
            total_pages,
            updated_at: now,
            paper,
        })
    }

    async fn delete_library_entry(
        &self,
        user_id: &str,
        paper_id: &str,
    ) -> Result<bool, DomainError> {
        let res =
            sqlx::query("DELETE FROM user_library_entries WHERE user_id = ? AND paper_id = ?")
                .bind(user_id)
                .bind(paper_id)
                .execute(&self.pool)
                .await
                .map_err(map_sqlx_err)?;

        Ok(res.rows_affected() > 0)
    }

    async fn get_cached_content(
        &self,
        paper_id: &str,
    ) -> Result<Option<PaperContent>, DomainError> {
        let row = if paper_id.contains(':') {
            sqlx::query("SELECT content_json FROM translated_contents WHERE cache_key = ?")
                .bind(paper_id)
                .fetch_optional(&self.pool)
                .await
                .map_err(map_sqlx_err)?
        } else {
            sqlx::query("SELECT content_json FROM extracted_contents WHERE paper_id = ?")
                .bind(paper_id)
                .fetch_optional(&self.pool)
                .await
                .map_err(map_sqlx_err)?
        };

        match row {
            Some(r) => {
                let json_str: String = r.try_get("content_json").map_err(map_sqlx_err)?;
                let parsed = serde_json::from_str(&json_str)
                    .map_err(|e| DomainError::Storage(format!("Cached content inválido: {e}")))?;
                Ok(Some(parsed))
            }
            None => Ok(None),
        }
    }

    async fn save_cached_content(
        &self,
        paper_id: &str,
        content: &PaperContent,
    ) -> Result<(), DomainError> {
        let content_json =
            serde_json::to_string(content).map_err(|e| DomainError::Storage(e.to_string()))?;
        let now = Utc::now().to_rfc3339();

        if let Some((base_id, lang)) = paper_id.split_once(':') {
            sqlx::query(
                r#"
                INSERT INTO translated_contents (cache_key, paper_id, target_lang, content_json, extracted_at)
                VALUES (?, ?, ?, ?, ?)
                ON CONFLICT(cache_key) DO UPDATE SET
                    content_json = excluded.content_json,
                    extracted_at = excluded.extracted_at
                "#,
            )
            .bind(paper_id)
            .bind(base_id)
            .bind(lang)
            .bind(&content_json)
            .bind(&now)
            .execute(&self.pool)
            .await
            .map_err(map_sqlx_err)?;
        } else {
            sqlx::query(
                r#"
                INSERT INTO extracted_contents (paper_id, content_json, extracted_at)
                VALUES (?, ?, ?)
                ON CONFLICT(paper_id) DO UPDATE SET
                    content_json = excluded.content_json,
                    extracted_at = excluded.extracted_at
                "#,
            )
            .bind(paper_id)
            .bind(&content_json)
            .bind(&now)
            .execute(&self.pool)
            .await
            .map_err(map_sqlx_err)?;
        }

        Ok(())
    }

    async fn get_cached_summary(
        &self,
        paper_id: &str,
        lang: &str,
    ) -> Result<Option<PaperSummary>, DomainError> {
        let cache_key = format!("{paper_id}:{lang}");
        let row = sqlx::query("SELECT summary_json FROM paper_summaries WHERE cache_key = ?")
            .bind(&cache_key)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_sqlx_err)?;

        match row {
            Some(r) => {
                let raw: String = r.try_get("summary_json").map_err(map_sqlx_err)?;
                let parsed = serde_json::from_str(&raw)
                    .map_err(|e| DomainError::Storage(format!("Resumen en caché inválido: {e}")))?;
                Ok(Some(parsed))
            }
            None => Ok(None),
        }
    }

    async fn save_cached_summary(
        &self,
        paper_id: &str,
        lang: &str,
        summary: &PaperSummary,
    ) -> Result<(), DomainError> {
        let cache_key = format!("{paper_id}:{lang}");
        let summary_json =
            serde_json::to_string(summary).map_err(|e| DomainError::Storage(e.to_string()))?;
        let now = Utc::now().to_rfc3339();
        sqlx::query(
            r#"
            INSERT INTO paper_summaries (cache_key, paper_id, lang, summary_json, generated_at)
            VALUES (?, ?, ?, ?, ?)
            ON CONFLICT(cache_key) DO UPDATE SET
                summary_json = excluded.summary_json,
                generated_at = excluded.generated_at
            "#,
        )
        .bind(&cache_key)
        .bind(paper_id)
        .bind(lang)
        .bind(&summary_json)
        .bind(&now)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }
}

#[async_trait]
impl TopicProfileRepository for SqliteRepository {
    async fn record_topic_delta(
        &self,
        user_id: &str,
        topic: &str,
        delta: f64,
    ) -> Result<(), DomainError> {
        let clean = topic.trim();
        if clean.is_empty() {
            return Ok(());
        }

        let now = Utc::now();
        let existing = sqlx::query(
            "SELECT weight, updated_at FROM user_topic_weights WHERE user_id = ? AND topic = ?",
        )
        .bind(user_id)
        .bind(clean)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_sqlx_err)?;

        let new_weight = if let Some(row) = existing {
            let old_weight: f64 = row.try_get("weight").map_err(map_sqlx_err)?;
            let updated_str: String = row.try_get("updated_at").map_err(map_sqlx_err)?;
            let decayed = apply_time_decay(old_weight, &updated_str, now);
            (decayed + delta).max(0.0)
        } else {
            delta.max(0.0)
        };

        sqlx::query(
            r#"
            INSERT INTO user_topic_weights (user_id, topic, weight, updated_at)
            VALUES (?, ?, ?, ?)
            ON CONFLICT(user_id, topic) DO UPDATE SET
                weight = excluded.weight,
                updated_at = excluded.updated_at
            "#,
        )
        .bind(user_id)
        .bind(clean)
        .bind(new_weight)
        .bind(now.to_rfc3339())
        .execute(&self.pool)
        .await
        .map_err(map_sqlx_err)?;

        Ok(())
    }

    async fn get_topic_affinities(&self, user_id: &str) -> Result<Vec<TopicAffinity>, DomainError> {
        let now = Utc::now();
        let rows = sqlx::query(
            "SELECT topic, weight, updated_at FROM user_topic_weights WHERE user_id = ?",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx_err)?;

        let mut scored: Vec<(String, f64)> = rows
            .into_iter()
            .filter_map(|row| {
                let topic: String = row.try_get("topic").ok()?;
                let weight: f64 = row.try_get("weight").ok()?;
                let updated: String = row.try_get("updated_at").ok()?;
                let decayed = apply_time_decay(weight, &updated, now);
                if decayed > 0.1 {
                    Some((topic, decayed))
                } else {
                    None
                }
            })
            .collect();

        scored.sort_by(|a, b| b.1.total_cmp(&a.1));
        scored.truncate(8);

        let total: f64 = scored.iter().map(|(_, w)| *w).sum();
        if total <= 0.0 {
            return Ok(Vec::new());
        }

        let affinities = scored
            .into_iter()
            .map(|(topic, score)| TopicAffinity {
                topic,
                score: (score * 100.0).round() / 100.0,
                percentage: ((score / total) * 100.0).round() as i32,
            })
            .collect();

        Ok(affinities)
    }

    async fn reset_profile(&self, user_id: &str) -> Result<(), DomainError> {
        sqlx::query("DELETE FROM user_topic_weights WHERE user_id = ?")
            .bind(user_id)
            .execute(&self.pool)
            .await
            .map_err(map_sqlx_err)?;
        sqlx::query("DELETE FROM user_dismissed_papers WHERE user_id = ?")
            .bind(user_id)
            .execute(&self.pool)
            .await
            .map_err(map_sqlx_err)?;
        Ok(())
    }

    async fn record_dismissed_paper(
        &self,
        user_id: &str,
        paper_id: &str,
        topic: Option<&str>,
        reason: &str,
    ) -> Result<(), DomainError> {
        sqlx::query(
            r#"
            INSERT INTO user_dismissed_papers (user_id, paper_id, topic, reason, created_at)
            VALUES (?, ?, ?, ?, ?)
            ON CONFLICT(user_id, paper_id) DO UPDATE SET
                topic = COALESCE(excluded.topic, user_dismissed_papers.topic),
                reason = excluded.reason,
                created_at = excluded.created_at
            "#,
        )
        .bind(user_id)
        .bind(paper_id)
        .bind(topic)
        .bind(reason)
        .bind(Utc::now().to_rfc3339())
        .execute(&self.pool)
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }

    async fn list_dismissed_paper_ids(&self, user_id: &str) -> Result<Vec<String>, DomainError> {
        let rows = sqlx::query("SELECT paper_id FROM user_dismissed_papers WHERE user_id = ?")
            .bind(user_id)
            .fetch_all(&self.pool)
            .await
            .map_err(map_sqlx_err)?;

        Ok(rows
            .into_iter()
            .filter_map(|r| r.try_get::<String, _>("paper_id").ok())
            .collect())
    }

    async fn set_manual_interests(
        &self,
        user_id: &str,
        topics: &[String],
    ) -> Result<(), DomainError> {
        let now = Utc::now().to_rfc3339();
        let mut tx = self.pool.begin().await.map_err(map_sqlx_err)?;
        sqlx::query("DELETE FROM user_topic_weights WHERE user_id = ?")
            .bind(user_id)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx_err)?;

        for topic in topics {
            sqlx::query(
                r#"
                INSERT INTO user_topic_weights (user_id, topic, weight, updated_at)
                VALUES (?, ?, ?, ?)
                ON CONFLICT(user_id, topic) DO UPDATE SET
                    weight = excluded.weight,
                    updated_at = excluded.updated_at
                "#,
            )
            .bind(user_id)
            .bind(topic)
            .bind(20.0_f64)
            .bind(&now)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx_err)?;
        }

        tx.commit().await.map_err(map_sqlx_err)?;
        Ok(())
    }
}

#[async_trait]
impl UserRepository for SqliteRepository {
    async fn create_user(&self, user: &AuthUser) -> Result<(), DomainError> {
        sqlx::query(
            r#"
            INSERT INTO users (id, email, display_name, password_hash, created_at)
            VALUES (?, ?, ?, ?, ?)
            "#,
        )
        .bind(&user.id)
        .bind(&user.email)
        .bind(&user.display_name)
        .bind(&user.password_hash)
        .bind(user.created_at.to_rfc3339())
        .execute(&self.pool)
        .await
        .map_err(|e| {
            let msg = e.to_string();
            if msg.contains("UNIQUE") {
                DomainError::Conflict("Ya existe una cuenta registrada con ese correo".to_string())
            } else {
                DomainError::Storage(msg)
            }
        })?;
        Ok(())
    }

    async fn find_user_by_email(&self, email: &str) -> Result<Option<AuthUser>, DomainError> {
        let row = sqlx::query(
            "SELECT id, email, display_name, password_hash, created_at FROM users WHERE email = ?",
        )
        .bind(email)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_sqlx_err)?;

        row.map(|r| row_to_auth_user(&r)).transpose()
    }

    async fn find_user_by_id(&self, user_id: &str) -> Result<Option<AuthUser>, DomainError> {
        let row = sqlx::query(
            "SELECT id, email, display_name, password_hash, created_at FROM users WHERE id = ?",
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_sqlx_err)?;

        row.map(|r| row_to_auth_user(&r)).transpose()
    }

    async fn store_refresh_token(&self, record: &RefreshTokenRecord) -> Result<(), DomainError> {
        sqlx::query(
            r#"
            INSERT INTO refresh_tokens (token_hash, user_id, expires_at, revoked_at, created_at)
            VALUES (?, ?, ?, ?, ?)
            "#,
        )
        .bind(&record.token_hash)
        .bind(&record.user_id)
        .bind(record.expires_at.to_rfc3339())
        .bind(record.revoked_at.map(|d| d.to_rfc3339()))
        .bind(Utc::now().to_rfc3339())
        .execute(&self.pool)
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }

    async fn find_refresh_token(
        &self,
        token_hash: &str,
    ) -> Result<Option<RefreshTokenRecord>, DomainError> {
        let row = sqlx::query(
            "SELECT token_hash, user_id, expires_at, revoked_at FROM refresh_tokens WHERE token_hash = ?",
        )
        .bind(token_hash)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_sqlx_err)?;

        match row {
            Some(r) => {
                let exp_str: String = r.try_get("expires_at").map_err(map_sqlx_err)?;
                let rev_str: Option<String> = r.try_get("revoked_at").map_err(map_sqlx_err)?;
                let expires_at = DateTime::parse_from_rfc3339(&exp_str)
                    .map(|dt| dt.with_timezone(&Utc))
                    .unwrap_or_else(|_| Utc::now());
                let revoked_at = rev_str.and_then(|s| {
                    DateTime::parse_from_rfc3339(&s)
                        .map(|dt| dt.with_timezone(&Utc))
                        .ok()
                });
                Ok(Some(RefreshTokenRecord {
                    token_hash: r.try_get("token_hash").map_err(map_sqlx_err)?,
                    user_id: r.try_get("user_id").map_err(map_sqlx_err)?,
                    expires_at,
                    revoked_at,
                }))
            }
            None => Ok(None),
        }
    }

    async fn revoke_refresh_token(&self, token_hash: &str) -> Result<(), DomainError> {
        sqlx::query("UPDATE refresh_tokens SET revoked_at = ? WHERE token_hash = ?")
            .bind(Utc::now().to_rfc3339())
            .bind(token_hash)
            .execute(&self.pool)
            .await
            .map_err(map_sqlx_err)?;
        Ok(())
    }
}

fn row_to_auth_user(r: &sqlx::sqlite::SqliteRow) -> Result<AuthUser, DomainError> {
    let created_str: String = r.try_get("created_at").map_err(map_sqlx_err)?;
    let created_at = DateTime::parse_from_rfc3339(&created_str)
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now());
    Ok(AuthUser {
        id: r.try_get("id").map_err(map_sqlx_err)?,
        email: r.try_get("email").map_err(map_sqlx_err)?,
        display_name: r.try_get("display_name").map_err(map_sqlx_err)?,
        password_hash: r.try_get("password_hash").map_err(map_sqlx_err)?,
        created_at,
    })
}

fn apply_time_decay(weight: f64, updated_rfc3339: &str, now: DateTime<Utc>) -> f64 {
    let parsed = DateTime::parse_from_rfc3339(updated_rfc3339)
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or(now);
    let days = (now - parsed).num_hours().max(0) as f64 / 24.0;
    weight * DAILY_DECAY_FACTOR.powf(days)
}

#[async_trait]
impl CollectionRepository for SqliteRepository {
    async fn list_collections(&self, user_id: &str) -> Result<Vec<PaperCollection>, DomainError> {
        let rows = sqlx::query(
            r#"
            SELECT id, name, description, color_hex, created_at, updated_at
            FROM collections
            WHERE user_id = ?
            ORDER BY updated_at DESC
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx_err)?;

        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let id: String = row.try_get("id").map_err(map_sqlx_err)?;
            let paper_ids = self.fetch_collection_paper_ids(&id).await?;
            let created_str: String = row.try_get("created_at").map_err(map_sqlx_err)?;
            let updated_str: String = row.try_get("updated_at").map_err(map_sqlx_err)?;
            let created_at = DateTime::parse_from_rfc3339(&created_str)
                .map(|dt| dt.with_timezone(&Utc))
                .unwrap_or_else(|_| Utc::now());
            let updated_at = DateTime::parse_from_rfc3339(&updated_str)
                .map(|dt| dt.with_timezone(&Utc))
                .unwrap_or_else(|_| Utc::now());

            out.push(PaperCollection {
                id,
                name: row.try_get("name").map_err(map_sqlx_err)?,
                description: row.try_get("description").map_err(map_sqlx_err)?,
                color_hex: row.try_get("color_hex").map_err(map_sqlx_err)?,
                paper_count: paper_ids.len(),
                paper_ids,
                created_at,
                updated_at,
            });
        }
        Ok(out)
    }

    async fn get_collection(
        &self,
        user_id: &str,
        collection_id: &str,
    ) -> Result<Option<PaperCollection>, DomainError> {
        let row = sqlx::query(
            r#"
            SELECT id, name, description, color_hex, created_at, updated_at
            FROM collections
            WHERE id = ? AND user_id = ?
            "#,
        )
        .bind(collection_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_sqlx_err)?;

        let Some(row) = row else {
            return Ok(None);
        };

        let id: String = row.try_get("id").map_err(map_sqlx_err)?;
        let paper_ids = self.fetch_collection_paper_ids(&id).await?;
        let created_str: String = row.try_get("created_at").map_err(map_sqlx_err)?;
        let updated_str: String = row.try_get("updated_at").map_err(map_sqlx_err)?;
        let created_at = DateTime::parse_from_rfc3339(&created_str)
            .map(|dt| dt.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now());
        let updated_at = DateTime::parse_from_rfc3339(&updated_str)
            .map(|dt| dt.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now());

        Ok(Some(PaperCollection {
            id,
            name: row.try_get("name").map_err(map_sqlx_err)?,
            description: row.try_get("description").map_err(map_sqlx_err)?,
            color_hex: row.try_get("color_hex").map_err(map_sqlx_err)?,
            paper_count: paper_ids.len(),
            paper_ids,
            created_at,
            updated_at,
        }))
    }

    async fn create_collection(
        &self,
        user_id: &str,
        id: &str,
        name: &str,
        description: Option<&str>,
        color_hex: Option<&str>,
    ) -> Result<PaperCollection, DomainError> {
        let now = Utc::now();
        let now_str = now.to_rfc3339();

        // Prevent hijacking another user's collection ID
        let owner: Option<String> =
            sqlx::query_scalar("SELECT user_id FROM collections WHERE id = ?")
                .bind(id)
                .fetch_optional(&self.pool)
                .await
                .map_err(map_sqlx_err)?;
        if let Some(existing_owner) = owner {
            if existing_owner != user_id {
                return Err(DomainError::Conflict(
                    "Ya existe una colección con ese identificador".to_string(),
                ));
            }
        }

        sqlx::query(
            r#"
            INSERT INTO collections (id, user_id, name, description, color_hex, created_at, updated_at)
            VALUES (?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                description = excluded.description,
                color_hex = COALESCE(excluded.color_hex, collections.color_hex),
                updated_at = excluded.updated_at
            "#,
        )
        .bind(id)
        .bind(user_id)
        .bind(name)
        .bind(description)
        .bind(color_hex)
        .bind(&now_str)
        .bind(&now_str)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx_err)?;

        self.get_collection(user_id, id).await?.ok_or_else(|| {
            DomainError::Storage("No se pudo recuperar la colección recién creada".to_string())
        })
    }

    async fn update_collection(
        &self,
        user_id: &str,
        collection_id: &str,
        name: &str,
        description: Option<&str>,
        color_hex: Option<&str>,
    ) -> Result<Option<PaperCollection>, DomainError> {
        let now_str = Utc::now().to_rfc3339();
        let res = sqlx::query(
            r#"
            UPDATE collections
            SET name = ?, description = ?, color_hex = COALESCE(?, color_hex), updated_at = ?
            WHERE id = ? AND user_id = ?
            "#,
        )
        .bind(name)
        .bind(description)
        .bind(color_hex)
        .bind(&now_str)
        .bind(collection_id)
        .bind(user_id)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx_err)?;

        if res.rows_affected() == 0 {
            return Ok(None);
        }
        self.get_collection(user_id, collection_id).await
    }

    async fn delete_collection(
        &self,
        user_id: &str,
        collection_id: &str,
    ) -> Result<bool, DomainError> {
        let res = sqlx::query("DELETE FROM collections WHERE id = ? AND user_id = ?")
            .bind(collection_id)
            .bind(user_id)
            .execute(&self.pool)
            .await
            .map_err(map_sqlx_err)?;
        Ok(res.rows_affected() > 0)
    }

    async fn add_paper_to_collection(
        &self,
        user_id: &str,
        collection_id: &str,
        paper_id: &str,
    ) -> Result<Option<PaperCollection>, DomainError> {
        let exists: Option<String> =
            sqlx::query_scalar("SELECT id FROM collections WHERE id = ? AND user_id = ?")
                .bind(collection_id)
                .bind(user_id)
                .fetch_optional(&self.pool)
                .await
                .map_err(map_sqlx_err)?;
        if exists.is_none() {
            return Ok(None);
        }

        let now_str = Utc::now().to_rfc3339();
        sqlx::query(
            r#"
            INSERT INTO collection_papers (collection_id, paper_id, added_at)
            VALUES (?, ?, ?)
            ON CONFLICT(collection_id, paper_id) DO NOTHING
            "#,
        )
        .bind(collection_id)
        .bind(paper_id)
        .bind(&now_str)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx_err)?;

        sqlx::query("UPDATE collections SET updated_at = ? WHERE id = ? AND user_id = ?")
            .bind(&now_str)
            .bind(collection_id)
            .bind(user_id)
            .execute(&self.pool)
            .await
            .map_err(map_sqlx_err)?;

        self.get_collection(user_id, collection_id).await
    }

    async fn remove_paper_from_collection(
        &self,
        user_id: &str,
        collection_id: &str,
        paper_id: &str,
    ) -> Result<bool, DomainError> {
        let exists: Option<String> =
            sqlx::query_scalar("SELECT id FROM collections WHERE id = ? AND user_id = ?")
                .bind(collection_id)
                .bind(user_id)
                .fetch_optional(&self.pool)
                .await
                .map_err(map_sqlx_err)?;
        if exists.is_none() {
            return Ok(false);
        }

        let res =
            sqlx::query("DELETE FROM collection_papers WHERE collection_id = ? AND paper_id = ?")
                .bind(collection_id)
                .bind(paper_id)
                .execute(&self.pool)
                .await
                .map_err(map_sqlx_err)?;

        if res.rows_affected() > 0 {
            let now_str = Utc::now().to_rfc3339();
            let _ =
                sqlx::query("UPDATE collections SET updated_at = ? WHERE id = ? AND user_id = ?")
                    .bind(&now_str)
                    .bind(collection_id)
                    .bind(user_id)
                    .execute(&self.pool)
                    .await;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    async fn get_collection_papers(
        &self,
        user_id: &str,
        collection_id: &str,
    ) -> Result<Option<(PaperCollection, Vec<Paper>)>, DomainError> {
        let Some(collection) = self.get_collection(user_id, collection_id).await? else {
            return Ok(None);
        };

        let rows = sqlx::query(
            r#"
            SELECT
                p.id, p.doi, p.title, p.authors_json, p.year, p.published_date, p.topic,
                p.topics_json, p.source, p.format, p.citations, p.abstract_text,
                p.oa_url, p.pdf_url, p.landing_url, p.language, p.field_tag, p.secondary_field_tag
            FROM collection_papers cp
            JOIN papers p ON p.id = cp.paper_id
            WHERE cp.collection_id = ?
            ORDER BY cp.added_at DESC
            "#,
        )
        .bind(collection_id)
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx_err)?;

        let mut papers = Vec::with_capacity(rows.len());
        for row in rows {
            papers.push(Self::row_to_paper(&row)?);
        }
        Ok(Some((collection, papers)))
    }
}

impl SqliteRepository {
    async fn fetch_collection_paper_ids(
        &self,
        collection_id: &str,
    ) -> Result<Vec<String>, DomainError> {
        let rows = sqlx::query(
            "SELECT paper_id FROM collection_papers WHERE collection_id = ? ORDER BY added_at DESC",
        )
        .bind(collection_id)
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx_err)?;

        Ok(rows
            .into_iter()
            .filter_map(|r| r.try_get::<String, _>("paper_id").ok())
            .collect())
    }
}

#[async_trait]
impl NoteRepository for SqliteRepository {
    async fn list_notes(
        &self,
        user_id: &str,
        paper_id: &str,
    ) -> Result<Vec<PaperNote>, DomainError> {
        let rows = sqlx::query(
            r#"
            SELECT id, paper_id, kind, page_number, section_heading, quote_text, body, color_hex, created_at, updated_at
            FROM paper_notes
            WHERE user_id = ? AND paper_id = ?
            ORDER BY COALESCE(page_number, 999999) ASC, created_at DESC
            "#,
        )
        .bind(user_id)
        .bind(paper_id)
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx_err)?;

        let mut notes = Vec::with_capacity(rows.len());
        for r in rows {
            notes.push(row_to_paper_note(&r)?);
        }
        Ok(notes)
    }

    async fn upsert_note(&self, user_id: &str, note: &PaperNote) -> Result<PaperNote, DomainError> {
        let existing_owner: Option<String> =
            sqlx::query_scalar("SELECT user_id FROM paper_notes WHERE id = ?")
                .bind(&note.id)
                .fetch_optional(&self.pool)
                .await
                .map_err(map_sqlx_err)?;
        if let Some(owner) = existing_owner {
            if owner != user_id {
                return Err(DomainError::Conflict(
                    "Ya existe una nota con ese identificador".to_string(),
                ));
            }
        }

        let created_str = note.created_at.to_rfc3339();
        let updated_str = note.updated_at.to_rfc3339();
        sqlx::query(
            r#"
            INSERT INTO paper_notes (
                id, user_id, paper_id, kind, page_number, section_heading, quote_text, body, color_hex, created_at, updated_at
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(id) DO UPDATE SET
                kind = excluded.kind,
                page_number = excluded.page_number,
                section_heading = excluded.section_heading,
                quote_text = excluded.quote_text,
                body = excluded.body,
                color_hex = excluded.color_hex,
                updated_at = excluded.updated_at
            "#,
        )
        .bind(&note.id)
        .bind(user_id)
        .bind(&note.paper_id)
        .bind(note.kind.as_str())
        .bind(note.page_number)
        .bind(&note.section_heading)
        .bind(&note.quote_text)
        .bind(&note.body)
        .bind(&note.color_hex)
        .bind(&created_str)
        .bind(&updated_str)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx_err)?;

        Ok(note.clone())
    }

    async fn delete_note(
        &self,
        user_id: &str,
        paper_id: &str,
        note_id: &str,
    ) -> Result<bool, DomainError> {
        let res =
            sqlx::query("DELETE FROM paper_notes WHERE id = ? AND user_id = ? AND paper_id = ?")
                .bind(note_id)
                .bind(user_id)
                .bind(paper_id)
                .execute(&self.pool)
                .await
                .map_err(map_sqlx_err)?;
        Ok(res.rows_affected() > 0)
    }
}

fn row_to_paper_note(row: &sqlx::sqlite::SqliteRow) -> Result<PaperNote, DomainError> {
    let kind_str: String = row.try_get("kind").map_err(map_sqlx_err)?;
    let created_str: String = row.try_get("created_at").map_err(map_sqlx_err)?;
    let updated_str: String = row.try_get("updated_at").map_err(map_sqlx_err)?;
    let created_at = DateTime::parse_from_rfc3339(&created_str)
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now());
    let updated_at = DateTime::parse_from_rfc3339(&updated_str)
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now());

    Ok(PaperNote {
        id: row.try_get("id").map_err(map_sqlx_err)?,
        paper_id: row.try_get("paper_id").map_err(map_sqlx_err)?,
        kind: NoteKind::parse(&kind_str).unwrap_or(NoteKind::Note),
        page_number: row.try_get("page_number").map_err(map_sqlx_err)?,
        section_heading: row.try_get("section_heading").map_err(map_sqlx_err)?,
        quote_text: row.try_get("quote_text").map_err(map_sqlx_err)?,
        body: row.try_get("body").map_err(map_sqlx_err)?,
        color_hex: row.try_get("color_hex").map_err(map_sqlx_err)?,
        created_at,
        updated_at,
    })
}
