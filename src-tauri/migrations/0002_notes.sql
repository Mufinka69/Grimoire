CREATE TABLE folders (
    id TEXT PRIMARY KEY,
    parent_id TEXT REFERENCES folders(id),
    name TEXT NOT NULL
) STRICT;
CREATE INDEX folders_parent ON folders(parent_id, name);

CREATE TABLE notes (
    search_id INTEGER PRIMARY KEY,
    id TEXT NOT NULL UNIQUE,
    folder_id TEXT REFERENCES folders(id),
    title TEXT NOT NULL,
    head_rev TEXT,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    FOREIGN KEY (id, head_rev) REFERENCES note_revisions(note_id, rev) DEFERRABLE INITIALLY DEFERRED
) STRICT;
CREATE INDEX notes_folder ON notes(folder_id, title);

CREATE TABLE note_working_copies (
    note_id TEXT PRIMARY KEY REFERENCES notes(id),
    generation INTEGER NOT NULL DEFAULT 0 CHECK (generation BETWEEN 0 AND 9007199254740991),
    latex TEXT NOT NULL DEFAULT '',
    template_version INTEGER NOT NULL DEFAULT 1,
    saved_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    last_edit_id TEXT,
    last_input_hash BLOB
) STRICT;

CREATE TABLE note_revisions (
    note_id TEXT NOT NULL REFERENCES notes(id),
    rev TEXT NOT NULL,
    ordinal INTEGER NOT NULL,
    latex TEXT NOT NULL,
    template_version INTEGER NOT NULL,
    generation INTEGER NOT NULL,
    operation_id TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    reason TEXT NOT NULL,
    PRIMARY KEY (note_id, rev),
    UNIQUE (note_id, ordinal),
    UNIQUE (note_id, operation_id, reason)
) STRICT;

-- The working-copy index is distinct from future revision and PDF indexes.
-- Keep it rebuildable from notes + note_working_copies, updating it in the writer transaction.
CREATE VIRTUAL TABLE note_search USING fts5(
    title, latex, tokenize='unicode61 remove_diacritics 2'
);

-- P1 presented this example without persisting it.
INSERT INTO notes (id, title) VALUES ('11111111-1111-4111-8111-111111111111', 'Granice ciągów');
INSERT INTO note_working_copies (note_id) SELECT id FROM notes;
INSERT INTO note_search (rowid, title, latex) SELECT rowid, title, '' FROM notes;
