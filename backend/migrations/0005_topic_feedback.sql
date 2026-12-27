-- Fase 2.2: Multi-field affinity tag & negative recommendation feedback
ALTER TABLE papers ADD COLUMN secondary_field_tag TEXT;

CREATE TABLE IF NOT EXISTS user_dismissed_papers (
    user_id TEXT NOT NULL,
    paper_id TEXT NOT NULL,
    topic TEXT,
    reason TEXT NOT NULL DEFAULT 'less_topic',
    created_at TEXT NOT NULL,
    PRIMARY KEY (user_id, paper_id)
);

CREATE INDEX IF NOT EXISTS idx_user_dismissed_user ON user_dismissed_papers(user_id);
