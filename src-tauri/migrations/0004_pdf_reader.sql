CREATE TABLE pdf_positions (
    document_id TEXT PRIMARY KEY NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    page INTEGER NOT NULL CHECK (page BETWEEN 1 AND 1000000),
    zoom INTEGER NOT NULL CHECK (zoom BETWEEN 50 AND 250),
    rotation INTEGER NOT NULL CHECK (rotation IN (0, 90, 180, 270))
) STRICT;

CREATE TABLE pdf_anchor_groups (
    operation_id TEXT PRIMARY KEY NOT NULL,
    document_id TEXT NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    asset_hash TEXT NOT NULL REFERENCES assets(hash),
    payload_hash TEXT NOT NULL
) STRICT;
CREATE INDEX pdf_anchor_groups_document ON pdf_anchor_groups(document_id);

CREATE TABLE pdf_anchors (
    id TEXT PRIMARY KEY NOT NULL,
    group_id TEXT NOT NULL REFERENCES pdf_anchor_groups(operation_id) ON DELETE CASCADE,
    page INTEGER NOT NULL CHECK (page BETWEEN 1 AND 1000000),
    quote TEXT NOT NULL CHECK (length(CAST(quote AS BLOB)) BETWEEN 1 AND 4096),
    quads TEXT NOT NULL,
    UNIQUE (group_id, page)
) STRICT;
CREATE INDEX pdf_anchors_page ON pdf_anchors(page, group_id);
