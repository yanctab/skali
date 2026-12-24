-- The pictures of the weekend post, at most one of each kind.
CREATE TABLE post_image (
    kind         text PRIMARY KEY CHECK (kind IN ('background', 'sample')),
    bytes        bytea NOT NULL,
    content_type text NOT NULL,
    size         integer NOT NULL,
    updated_at   timestamptz NOT NULL DEFAULT now()
);
