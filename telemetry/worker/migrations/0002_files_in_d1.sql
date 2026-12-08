-- Keep files in D1 instead of R2 (#253): R2 needs a card on the account,
-- and on the free plan D1 and Workers can only fail, never bill.
-- `files` held only an index of R2 objects; no rows exist yet.
DELETE FROM files;
ALTER TABLE files DROP COLUMN r2_key;
ALTER TABLE files ADD COLUMN content_type TEXT NOT NULL DEFAULT 'application/json';
ALTER TABLE files ADD COLUMN body TEXT NOT NULL DEFAULT '';
CREATE INDEX files_kind_day ON files (kind, uploaded_day);
