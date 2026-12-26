-- Where the calendar's events come from, the events, and the log of the syncs
CREATE TABLE source (
    id         bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name       text NOT NULL UNIQUE,
    kind       text NOT NULL CHECK (kind IN ('svenskalag')),
    settings   jsonb NOT NULL,
    sync_daily boolean NOT NULL DEFAULT true,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE event (
    id          bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    origin      text NOT NULL CHECK (origin IN ('svenskalag', 'manual')),
    source_id   bigint REFERENCES source ON DELETE CASCADE,
    -- What the source calls the event: a calendar's UID
    source_ref  text,
    kind        text NOT NULL CHECK (kind IN ('match', 'cup', 'practice', 'event')),
    status      text NOT NULL CHECK (status IN ('scheduled', 'cancelled')),
    -- Empty for a club event
    team        text NOT NULL,
    title       text NOT NULL,
    home        text,
    away        text,
    series      text,
    starts_at   timestamptz NOT NULL,
    ends_at     timestamptz NOT NULL,
    all_day     boolean NOT NULL,
    gathers_at  timestamptz NOT NULL,
    venue       text NOT NULL,
    description text NOT NULL,
    -- The id only: account rows are never removed (ADR 0016)
    created_by  bigint REFERENCES skali.users (id),
    synced_at   timestamptz,
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (source_id, source_ref),
    -- An imported event is of a source; a manual one is of none
    CHECK ((origin = 'manual') = (source_id IS NULL)),
    CHECK ((origin = 'manual') = (source_ref IS NULL))
);

CREATE TABLE run (
    id            bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    source_id     bigint NOT NULL REFERENCES source ON DELETE CASCADE,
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
CREATE INDEX ON run (source_id, id DESC);
