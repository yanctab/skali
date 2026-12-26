-- The settings of the weekend post: at most one row. A template and the look
-- are empty until saved: the program has the defaults.
CREATE TABLE post_settings (
    id            integer PRIMARY KEY CHECK (id = 1),
    home_venues   text[] NOT NULL DEFAULT '{}',
    updated_at    timestamptz NOT NULL DEFAULT now(),
    post_template text,
    line_template text,
    day_template  text,
    -- The look of the picture, as it was written and checked
    look          jsonb
);

-- The pictures of the weekend post, at most one of each kind
CREATE TABLE post_image (
    kind         text PRIMARY KEY CHECK (kind IN ('background', 'sample')),
    bytes        bytea NOT NULL,
    content_type text NOT NULL,
    size         integer NOT NULL,
    updated_at   timestamptz NOT NULL DEFAULT now()
);
