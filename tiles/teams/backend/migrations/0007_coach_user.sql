-- The user a coach is linked to
ALTER TABLE coach ADD COLUMN user_id bigint REFERENCES skali.users (id);
