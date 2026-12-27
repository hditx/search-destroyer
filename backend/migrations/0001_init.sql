CREATE TABLE IF NOT EXISTS papers (
    id TEXT PRIMARY KEY NOT NULL,
    doi TEXT,
    title TEXT NOT NULL,
    authors_json TEXT NOT NULL,
    year INTEGER NOT NULL,
    published_date TEXT,
    topic TEXT NOT NULL,
    topics_json TEXT NOT NULL,
    source TEXT NOT NULL,
    format TEXT NOT NULL,
    citations INTEGER NOT NULL DEFAULT 0,
    abstract_text TEXT,
    oa_url TEXT,
    pdf_url TEXT,
    landing_url TEXT,
    cached_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS library_entries (
    paper_id TEXT PRIMARY KEY NOT NULL,
    status TEXT NOT NULL,
    progress_pct INTEGER NOT NULL DEFAULT 0,
    current_page INTEGER,
    total_pages INTEGER,
    updated_at TEXT NOT NULL,
    FOREIGN KEY (paper_id) REFERENCES papers(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS topic_weights (
    topic TEXT PRIMARY KEY NOT NULL,
    weight REAL NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS extracted_contents (
    paper_id TEXT PRIMARY KEY NOT NULL,
    content_json TEXT NOT NULL,
    extracted_at TEXT NOT NULL,
    FOREIGN KEY (paper_id) REFERENCES papers(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_library_status ON library_entries(status);
CREATE INDEX IF NOT EXISTS idx_papers_topic ON papers(topic);
