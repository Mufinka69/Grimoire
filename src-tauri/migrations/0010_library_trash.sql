-- Keep IDs, revisions, import receipts, annotations and immutable objects in place.
ALTER TABLE folders ADD COLUMN trashed INTEGER NOT NULL DEFAULT 0 CHECK (trashed IN (0,1));
ALTER TABLE notes ADD COLUMN trashed INTEGER NOT NULL DEFAULT 0 CHECK (trashed IN (0,1));
ALTER TABLE documents ADD COLUMN trashed INTEGER NOT NULL DEFAULT 0 CHECK (trashed IN (0,1));
