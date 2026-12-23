-- What a whole crawl keeps of a page. `fetched` is when the run that last
-- asked for the page started.
ALTER TABLE page
    ADD COLUMN section text NOT NULL DEFAULT '',
    -- `ok` is a page of the library. The others are kept so that they are not
    -- asked for again before they are due, and hold no text.
    ADD COLUMN status text NOT NULL DEFAULT 'ok' CHECK (status IN ('ok', 'gone', 'redirect')),
    -- The page a redirect leads to, when it is one of the site's to crawl
    ADD COLUMN redirect_to text,
    -- The pages of the site that the page links to, so that they are found
    -- also in a run that does not fetch it
    ADD COLUMN links text[] NOT NULL DEFAULT '{}';
