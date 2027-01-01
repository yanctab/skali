-- A sync that moved or removed the game of an open request marks it for the
-- handler to look at
ALTER TABLE request ADD COLUMN to_review boolean NOT NULL DEFAULT false;
-- Whether Send to coaches has told them of that change
ALTER TABLE request ADD COLUMN review_sent boolean NOT NULL DEFAULT false;
-- When the request ended: it is then shown to nobody
ALTER TABLE request ADD COLUMN closed_at timestamptz;
