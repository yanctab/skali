-- What a whole crawl keeps of a page. `fetched` is when the run that last
-- asked for the page started.
ALTER TABLE page
    ADD COLUMN section text NOT NULL DEFAULT '';
