-- Where a page comes from: the crawler's site, or an upload by an admin. The
-- pages there are come from the site.
ALTER TABLE page
    ADD COLUMN origin text NOT NULL DEFAULT 'site' CHECK (origin IN ('site', 'upload')),
    -- The name of the uploaded file; empty for a page of the site
    ADD COLUMN file_name text NOT NULL DEFAULT '';
