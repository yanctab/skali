-- The one Svenskalag source, with its sections and excludes
CREATE TABLE source (
    -- One row only
    only_one   boolean PRIMARY KEY DEFAULT true CHECK (only_one),
    start_url  text NOT NULL,
    other_urls text[] NOT NULL,
    pause_ms   bigint NOT NULL,
    max_pages  bigint NOT NULL,
    user_agent text NOT NULL,
    content_id text NOT NULL,
    cut_at     text[] NOT NULL,
    remove     text[] NOT NULL,
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE section (
    position    integer PRIMARY KEY,
    name        text NOT NULL UNIQUE,
    description text NOT NULL,
    patterns    text[] NOT NULL,
    interval    text NOT NULL CHECK (interval IN ('1d', '7d', '30d', 'once'))
);

CREATE TABLE exclude (
    position integer PRIMARY KEY,
    pattern  text NOT NULL
);
