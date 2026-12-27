CREATE TABLE IF NOT EXISTS users (
    id TEXT PRIMARY KEY NOT NULL,
    email TEXT UNIQUE NOT NULL,
    display_name TEXT NOT NULL,
    password_hash TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS refresh_tokens (
    token_hash TEXT PRIMARY KEY NOT NULL,
    user_id TEXT NOT NULL,
    expires_at TEXT NOT NULL,
    revoked_at TEXT,
    created_at TEXT NOT NULL,
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS user_library_entries (
    user_id TEXT NOT NULL,
    paper_id TEXT NOT NULL,
    status TEXT NOT NULL,
    progress_pct INTEGER NOT NULL DEFAULT 0,
    current_page INTEGER,
    total_pages INTEGER,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (user_id, paper_id),
    FOREIGN KEY (paper_id) REFERENCES papers(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS user_topic_weights (
    user_id TEXT NOT NULL,
    topic TEXT NOT NULL,
    weight REAL NOT NULL,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (user_id, topic)
);

-- Preserve any existing single-user dev data under 'dev-local-user'
INSERT OR IGNORE INTO user_library_entries (user_id, paper_id, status, progress_pct, current_page, total_pages, updated_at)
SELECT 'dev-local-user', paper_id, status, progress_pct, current_page, total_pages, updated_at
FROM library_entries;

INSERT OR IGNORE INTO user_topic_weights (user_id, topic, weight, updated_at)
SELECT 'dev-local-user', topic, weight, updated_at
FROM topic_weights;

CREATE INDEX IF NOT EXISTS idx_user_library_user_status ON user_library_entries(user_id, status);
CREATE INDEX IF NOT EXISTS idx_refresh_tokens_user ON refresh_tokens(user_id);
