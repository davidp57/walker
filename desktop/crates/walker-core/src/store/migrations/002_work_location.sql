-- Work location per day (issue #184, L9): where a whole day was worked — 'office' or 'home'.
-- A row overrides the weekly rhythm in settings; past days are realised, future days planned (L9b).
CREATE TABLE work_locations (
    date TEXT PRIMARY KEY,
    location TEXT NOT NULL CHECK (location IN ('office', 'home'))
);
