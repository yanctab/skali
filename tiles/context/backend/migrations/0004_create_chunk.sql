-- What a search hit names its page by
ALTER TABLE page ADD COLUMN id bigint GENERATED ALWAYS AS IDENTITY UNIQUE;

-- The pieces of a page that are searched: the text under each `##` and `###`
-- heading, and what comes before the first
CREATE TABLE chunk (
    page     text NOT NULL REFERENCES page (path) ON DELETE CASCADE,
    -- The chunk's place in the page
    position integer NOT NULL,
    title    text NOT NULL,
    -- The headings the chunk is under, a line each
    headings text NOT NULL,
    body     text NOT NULL,
    -- A match in the title or a heading weighs more than one in the body
    search   tsvector NOT NULL GENERATED ALWAYS AS (
        setweight(to_tsvector('swedish', title || ' ' || headings), 'A')
            || setweight(to_tsvector('swedish', body), 'D')
    ) STORED,
    PRIMARY KEY (page, position)
);

CREATE INDEX chunk_search ON chunk USING gin (search);
