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

-- Who the post is mailed to: plain addresses, not skali users
CREATE TABLE post_mail_recipient (
    id         bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    address    text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE UNIQUE INDEX post_mail_recipient_address ON post_mail_recipient (lower(address));
