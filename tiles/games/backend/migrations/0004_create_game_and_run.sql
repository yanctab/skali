-- The games of a season, and the log of its syncs
CREATE TABLE game (
    id         bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    season_id  bigint NOT NULL REFERENCES season ON DELETE CASCADE,
    source     text NOT NULL CHECK (source IN ('svenskalag')),
    -- What the source calls the game: a calendar's UID
    source_ref text NOT NULL,
    kind       text NOT NULL CHECK (kind IN ('match', 'cup')),
    status     text NOT NULL CHECK (status IN ('scheduled', 'cancelled')),
    team       text NOT NULL,
    home       text,
    away       text,
    series     text,
    title      text NOT NULL,
    starts_at  timestamptz NOT NULL,
    ends_at    timestamptz NOT NULL,
    all_day    boolean NOT NULL,
    gathers_at timestamptz NOT NULL,
    venue      text NOT NULL,
    synced_at  timestamptz NOT NULL,
    UNIQUE (season_id, source, source_ref)
);
CREATE TABLE run (
    id            bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    season_id     bigint NOT NULL REFERENCES season ON DELETE CASCADE,
    trigger       text NOT NULL CHECK (trigger IN ('manual', 'schedule', 'cli')),
    -- The id only: account rows are never removed (ADR 0016)
    actor_user_id bigint REFERENCES skali.users (id),
    started_at    timestamptz NOT NULL,
    finished_at   timestamptz NOT NULL,
    result        text NOT NULL CHECK (result IN ('ok', 'failed', 'stopped')),
    added         integer NOT NULL,
    updated       integer NOT NULL,
    cancelled     integer NOT NULL,
    deleted       integer NOT NULL,
    error         text
);
