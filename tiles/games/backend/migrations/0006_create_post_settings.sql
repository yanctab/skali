-- The settings of the weekend post: at most one row.
CREATE TABLE post_settings (
    id integer PRIMARY KEY CHECK (id = 1),
    home_venues text[] NOT NULL DEFAULT '{}',
    updated_at timestamptz NOT NULL DEFAULT now()
);
