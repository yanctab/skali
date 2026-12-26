-- How each sending of the weekend post went. A scheduled sending is one row
-- per weekend; other sendings of a weekend are rows with scheduled off
ALTER TABLE post_sending
    DROP CONSTRAINT post_sending_pkey,
    ADD COLUMN id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    ADD COLUMN scheduled boolean NOT NULL DEFAULT true,
    -- Without one the sending is under way, or was interrupted
    ADD COLUMN result text CHECK (
        result IN ('sent', 'partly_failed', 'failed', 'no_games', 'no_recipients')
    ),
    ADD COLUMN reason text,
    -- Ids of post_mail_recipient, so that no address stays in the history:
    -- those who got the post, and those it could not be sent to
    ADD COLUMN reached bigint[] NOT NULL DEFAULT '{}',
    ADD COLUMN unreached bigint[] NOT NULL DEFAULT '{}';

UPDATE post_sending SET result = 'sent';

-- What keeps a weekend from being mailed twice, also by two ticks at once
CREATE UNIQUE INDEX post_sending_weekend ON post_sending (saturday) WHERE scheduled;
