ALTER TABLE papers ADD COLUMN language TEXT;

CREATE TABLE IF NOT EXISTS translated_contents (
    cache_key TEXT PRIMARY KEY NOT NULL,
    paper_id TEXT NOT NULL,
    target_lang TEXT NOT NULL,
    content_json TEXT NOT NULL,
    extracted_at TEXT NOT NULL,
    FOREIGN KEY (paper_id) REFERENCES papers(id) ON DELETE CASCADE
);
