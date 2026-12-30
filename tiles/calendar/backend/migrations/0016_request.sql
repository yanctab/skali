-- A request for a new time of a game: who asks, the game as it was then (it
-- can move or go from the calendar), and the suggested times
CREATE TABLE request (
    id          bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    state       text NOT NULL
                CHECK (state IN ('draft', 'requested', 'in_progress', 'accepted')),
    -- The id only: account rows are never removed (ADR 0016)
    requester   bigint NOT NULL REFERENCES skali.users (id),
    -- No key to `event`: a request outlives its game
    event_id    bigint NOT NULL,
    -- What the calendar's source calls the game; empty for a manual one
    uid         text,
    origin      text NOT NULL,
    team        text NOT NULL,
    title       text NOT NULL,
    home        text,
    away        text,
    series      text,
    starts_at   timestamptz NOT NULL,
    ends_at     timestamptz NOT NULL,
    gathers_at  timestamptz NOT NULL,
    all_day     boolean NOT NULL,
    venue       text NOT NULL,
    -- The start that was agreed to, of an accepted request
    agreed_at   timestamptz,
    comment     text NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now(),
    CHECK ((state = 'accepted') = (agreed_at IS NOT NULL))
);
-- One draft of a game to each requester
CREATE UNIQUE INDEX request_draft ON request (requester, event_id) WHERE state = 'draft';

CREATE TABLE request_suggestion (
    request_id  bigint NOT NULL REFERENCES request ON DELETE CASCADE,
    -- In the order the requester prefers them
    position    smallint NOT NULL,
    day         date NOT NULL,
    -- Without `earliest` there is no time; without `latest` the game gathers then
    earliest    time,
    latest      time,
    PRIMARY KEY (request_id, position),
    CHECK (latest IS NULL OR latest > earliest)
);
