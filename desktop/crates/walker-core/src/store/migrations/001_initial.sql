-- Native schema v1 (ADR-0017): one user, no Organization. Dates are ISO 'YYYY-MM-DD' text,
-- times are minutes since midnight, JSON values are text.

CREATE TABLE codes (
    id INTEGER PRIMARY KEY,
    number TEXT NOT NULL,
    label TEXT NOT NULL,
    name TEXT NOT NULL,
    color TEXT NOT NULL,
    customer TEXT,
    code_type TEXT,
    -- NULL for a real code; the real code a virtual code borrows number, label and activities from.
    real_code_id INTEGER REFERENCES codes (id),
    backing_only INTEGER NOT NULL DEFAULT 0,
    obsolete INTEGER NOT NULL DEFAULT 0,
    missing_from_catalog_at TEXT,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE UNIQUE INDEX codes_real_number ON codes (number) WHERE real_code_id IS NULL;
CREATE UNIQUE INDEX codes_virtual_name ON codes (name) WHERE real_code_id IS NOT NULL;

CREATE TABLE activities (
    id INTEGER PRIMARY KEY,
    code_id INTEGER NOT NULL REFERENCES codes (id) ON DELETE CASCADE,
    code TEXT NOT NULL,
    label TEXT NOT NULL
);
CREATE INDEX activities_code ON activities (code_id);

CREATE TABLE reference_codes (
    number TEXT PRIMARY KEY,
    label TEXT NOT NULL,
    name TEXT NOT NULL,
    customer TEXT,
    code_type TEXT,
    activities TEXT NOT NULL DEFAULT '[]',
    search_blob TEXT NOT NULL DEFAULT ''
);

CREATE TABLE tasks (
    id INTEGER PRIMARY KEY,
    title TEXT NOT NULL,
    description TEXT,
    status TEXT NOT NULL,
    priority TEXT CHECK (priority IS NULL OR priority IN ('low', 'medium', 'high')),
    due_date TEXT,
    tags TEXT NOT NULL DEFAULT '[]',
    code_id INTEGER REFERENCES codes (id) ON DELETE SET NULL,
    recurrence_rule TEXT,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE entries (
    id INTEGER PRIMARY KEY,
    date TEXT NOT NULL,
    start_minute INTEGER NOT NULL,
    end_minute INTEGER,
    code_id INTEGER REFERENCES codes (id),
    activity TEXT,
    description TEXT,
    task_id INTEGER REFERENCES tasks (id) ON DELETE SET NULL,
    source TEXT,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CHECK (end_minute IS NULL OR end_minute >= start_minute)
);
CREATE INDEX entries_date ON entries (date, start_minute);
CREATE INDEX entries_code ON entries (code_id);
-- At most one running Entry (the Timer), enforced by the database.
CREATE UNIQUE INDEX entries_one_running ON entries ((end_minute IS NULL)) WHERE end_minute IS NULL;

CREATE TABLE absences (
    date TEXT PRIMARY KEY,
    reason TEXT NOT NULL
);

CREATE TABLE checklist_marks (
    period_start TEXT NOT NULL,
    code_id INTEGER NOT NULL REFERENCES codes (id) ON DELETE CASCADE,
    activity TEXT NOT NULL,
    day INTEGER NOT NULL,
    entered INTEGER NOT NULL,
    PRIMARY KEY (period_start, code_id, activity, day)
);

-- Key/value settings; values are JSON.
CREATE TABLE settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE import_log (
    id INTEGER PRIMARY KEY,
    imported_at TEXT NOT NULL,
    source TEXT NOT NULL,
    backup TEXT NOT NULL,
    summary TEXT NOT NULL
);
