-- Fase 4.3: Structured Paper Summaries & Assisted Glossary cache
CREATE TABLE IF NOT EXISTS paper_summaries (
    cache_key TEXT PRIMARY KEY NOT NULL,
    paper_id TEXT NOT NULL,
    lang TEXT NOT NULL,
    summary_json TEXT NOT NULL,
    generated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_paper_summaries_paper ON paper_summaries(paper_id);
