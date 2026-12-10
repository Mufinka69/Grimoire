
CREATE TABLE pdf_index (
    document_id TEXT PRIMARY KEY NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    extraction_version INTEGER NOT NULL,
    page_count INTEGER NOT NULL CHECK (page_count BETWEEN 1 AND 10000),
    completed_pages INTEGER NOT NULL CHECK (completed_pages BETWEEN 0 AND page_count),
    run_id TEXT NOT NULL,
    claim_id TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('running', 'cancelled', 'complete')),
    has_text INTEGER NOT NULL CHECK (has_text IN (0, 1)),
    CHECK ((status = 'complete') = (completed_pages = page_count))
) STRICT;
CREATE UNIQUE INDEX pdf_single_active ON pdf_index ((1)) WHERE status = 'running';

CREATE TABLE pdf_pages (
    rowid INTEGER PRIMARY KEY,
    document_id TEXT NOT NULL REFERENCES pdf_index(document_id) ON DELETE CASCADE,
    page INTEGER NOT NULL CHECK (page BETWEEN 1 AND 10000),
    text TEXT NOT NULL,
    truncated INTEGER NOT NULL CHECK (truncated IN (0, 1)),
    UNIQUE (document_id, page)
) STRICT;

-- Derived index. Keep writes in the same writer transaction as the page and checkpoint.
CREATE VIRTUAL TABLE pdf_page_search USING fts5(
    text,
    content = '',
    contentless_delete = 1,
    tokenize = 'unicode61 remove_diacritics 2'
);
