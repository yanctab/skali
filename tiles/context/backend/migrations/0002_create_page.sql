-- The library's pages
CREATE TABLE page (
    -- The path on the site, with its query
    path     text PRIMARY KEY,
    url      text NOT NULL,
    title    text NOT NULL,
    markdown text NOT NULL,
    -- SHA-256 of the Markdown
    hash     bytea NOT NULL,
    fetched  timestamptz NOT NULL,
    -- When the Markdown last differed from the fetch before
    changed  timestamptz NOT NULL
);
