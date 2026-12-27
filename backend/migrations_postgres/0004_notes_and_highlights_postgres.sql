-- Fase 4.1: User-owned Notes, Highlights and Page Bookmarks (PostgreSQL)
CREATE TABLE IF NOT EXISTS paper_notes (
    id TEXT PRIMARY KEY NOT NULL,
    user_id TEXT NOT NULL,
    paper_id TEXT NOT NULL,
    kind TEXT NOT NULL DEFAULT 'note',
    page_number INTEGER,
    section_heading TEXT,
    quote_text TEXT,
    body TEXT,
    color_hex TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_pg_paper_notes_user_paper
    ON paper_notes(user_id, paper_id, page_number);
