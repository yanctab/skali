-- The weekly mail of the weekend post: at most one row of settings. Without a
-- row the program has the defaults.
CREATE TABLE post_mail_settings (
    id               integer PRIMARY KEY CHECK (id = 1),
    enabled          boolean NOT NULL,
    -- 1 is Monday, 7 is Sunday
    weekday          smallint NOT NULL CHECK (weekday BETWEEN 1 AND 7),
    subject_template text NOT NULL,
    updated_at       timestamptz NOT NULL DEFAULT now()
);
