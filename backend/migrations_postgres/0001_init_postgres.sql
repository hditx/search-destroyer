-- Complete PostgreSQL schema for production multi-user deployment of PaperPulse
CREATE TABLE IF NOT EXISTS users (
    id TEXT PRIMARY KEY NOT NULL,
    email TEXT UNIQUE NOT NULL,
    display_name TEXT NOT NULL,
    password_hash TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS refresh_tokens (
    token_hash TEXT PRIMARY KEY NOT NULL,
    user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    expires_at TIMESTAMPTZ NOT NULL,
    revoked_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS papers (
    id TEXT PRIMARY KEY NOT NULL,
    doi TEXT,
    title TEXT NOT NULL,
    authors_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    year INTEGER NOT NULL,
    published_date TEXT,
    topic TEXT NOT NULL,
    topics_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    source TEXT NOT NULL,
    format TEXT NOT NULL,
    citations INTEGER NOT NULL DEFAULT 0,
    abstract_text TEXT,
    oa_url TEXT,
    pdf_url TEXT,
    landing_url TEXT,
    language TEXT,
    field_tag TEXT,
    cached_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS user_library_entries (
    user_id TEXT NOT NULL,
    paper_id TEXT NOT NULL REFERENCES papers(id) ON DELETE CASCADE,
    status TEXT NOT NULL,
    progress_pct INTEGER NOT NULL DEFAULT 0,
    current_page INTEGER,
    total_pages INTEGER,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (user_id, paper_id)
);

CREATE TABLE IF NOT EXISTS user_topic_weights (
    user_id TEXT NOT NULL,
    topic TEXT NOT NULL,
    weight DOUBLE PRECISION NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (user_id, topic)
);

CREATE TABLE IF NOT EXISTS extracted_contents (
    paper_id TEXT PRIMARY KEY NOT NULL REFERENCES papers(id) ON DELETE CASCADE,
    content_json JSONB NOT NULL,
    extracted_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS translated_contents (
    cache_key TEXT PRIMARY KEY NOT NULL,
    paper_id TEXT NOT NULL REFERENCES papers(id) ON DELETE CASCADE,
    target_lang TEXT NOT NULL,
    content_json JSONB NOT NULL,
    extracted_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_pg_user_library_status ON user_library_entries(user_id, status);
CREATE INDEX IF NOT EXISTS idx_pg_papers_topic ON papers(topic);
CREATE INDEX IF NOT EXISTS idx_pg_refresh_tokens_user ON refresh_tokens(user_id);
