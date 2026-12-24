-- The last runs of the crawl
CREATE TABLE run (
    id         bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    started    timestamptz NOT NULL DEFAULT now(),
    -- Not known while the run is going, or if it was interrupted
    ended      timestamptz,
    -- The id only: account rows are never removed (ADR 0016). None when skali
    -- itself started the run.
    started_by bigint REFERENCES skali.users (id),
    status     text NOT NULL DEFAULT 'running'
               CHECK (status IN ('running', 'done', 'done_with_errors', 'failed', 'interrupted')),
    new        bigint NOT NULL DEFAULT 0,
    changed    bigint NOT NULL DEFAULT 0,
    unchanged  bigint NOT NULL DEFAULT 0,
    removed    bigint NOT NULL DEFAULT 0,
    errors     text[] NOT NULL DEFAULT '{}'
);
