-- A weekend whose picture cannot be made is held: the weekly mail is not sent,
-- and reason says why. The game and the side are those of a name that is too
-- wide for the picture
ALTER TABLE post_sending
    DROP CONSTRAINT post_sending_result_check,
    ADD CONSTRAINT post_sending_result_check CHECK (
        result IN ('sent', 'partly_failed', 'failed', 'no_games', 'no_recipients', 'held')
    ),
    ADD COLUMN held_game text,
    ADD COLUMN held_side text CHECK (held_side IN ('home', 'away')),
    -- Whether the mail that says the weekend is held went out: it goes once
    ADD COLUMN held_told boolean NOT NULL DEFAULT false;

-- Who is told when the weekly mail is held; with nobody here, every admin
CREATE TABLE post_mail_held (
    id         bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    address    text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE UNIQUE INDEX post_mail_held_address ON post_mail_held (lower(address));
