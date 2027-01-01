-- The handler's work on a request: a declined state, the handler's comment and
-- the time the handler suggests instead
ALTER TABLE request DROP CONSTRAINT request_state_check;
ALTER TABLE request ADD CONSTRAINT request_state_check
    CHECK (state IN ('draft', 'requested', 'in_progress', 'accepted', 'declined'));
ALTER TABLE request
    ADD COLUMN answer         text NOT NULL DEFAULT '',
    ADD COLUMN offer_day      date,
    ADD COLUMN offer_earliest time,
    ADD COLUMN offer_latest   time,
    ADD CHECK (offer_day IS NOT NULL OR (offer_earliest IS NULL AND offer_latest IS NULL)),
    ADD CHECK (offer_latest IS NULL OR offer_latest > offer_earliest);
