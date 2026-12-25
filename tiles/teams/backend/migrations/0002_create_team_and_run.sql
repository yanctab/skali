-- The teams
CREATE TABLE team (
    id            bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name          text NOT NULL,
    origin        text NOT NULL CHECK (origin IN ('svenskalag', 'manual')),
    -- The path of the team's page, which the team is known by; none for a
    -- manual team
    source_ref    text UNIQUE,
    -- The heading it is listed under; empty when there is none
    group_heading text NOT NULL DEFAULT '',
    status        text NOT NULL DEFAULT 'active'
                  CHECK (status IN ('active', 'delisted', 'removed')),
    -- Its place in the team list
    position      integer NOT NULL DEFAULT 0
);

-- The last syncs
CREATE TABLE run (
    id           bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    started      timestamptz NOT NULL DEFAULT now(),
    -- Not known while the run is going, or if it was interrupted
    ended        timestamptz,
    -- The id only: account rows are never removed (ADR 0016)
    started_by   bigint REFERENCES skali.users (id),
    status       text NOT NULL DEFAULT 'running'
                 CHECK (status IN ('running', 'done', 'done_with_errors', 'failed', 'interrupted')),
    added        bigint NOT NULL DEFAULT 0,
    updated      bigint NOT NULL DEFAULT 0,
    errors       text[] NOT NULL DEFAULT '{}',
    -- How far a run that is going has come
    fetched      bigint NOT NULL DEFAULT 0,
    queue_left   bigint NOT NULL DEFAULT 0,
    current_page text
);
