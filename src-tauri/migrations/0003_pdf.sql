CREATE TABLE assets (
    hash TEXT PRIMARY KEY CHECK (length(hash) = 64 AND hash NOT GLOB '*[^0-9a-f]*'),
    mime TEXT NOT NULL,
    bytes INTEGER NOT NULL CHECK (bytes > 0),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;

CREATE TABLE documents (
    id TEXT PRIMARY KEY,
    asset_hash TEXT NOT NULL REFERENCES assets(hash),
    folder_id TEXT REFERENCES folders(id),
    title TEXT NOT NULL,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;
CREATE INDEX documents_folder ON documents(folder_id, title);
CREATE INDEX documents_asset ON documents(asset_hash);

CREATE TABLE pdf_imports (
    operation_id TEXT PRIMARY KEY,
    folder_id TEXT REFERENCES folders(id),
    document_id TEXT NOT NULL UNIQUE REFERENCES documents(id)
) STRICT;

CREATE VIRTUAL TABLE document_search USING fts5(title, tokenize='unicode61 remove_diacritics 2');
