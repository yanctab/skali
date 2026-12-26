-- How each user left the filter of each reading tile
CREATE TABLE saved_filter (
    -- The id only: account rows are never removed (ADR 0016)
    user_id    bigint NOT NULL REFERENCES skali.users (id),
    tile_id    text NOT NULL,
    filter     jsonb NOT NULL,
    updated_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (user_id, tile_id)
);
