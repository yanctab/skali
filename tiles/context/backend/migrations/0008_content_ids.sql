-- The content element setting is a list of ids, tried in order. The old
-- default gets the id of the newer Svenskalag template too.
ALTER TABLE source RENAME COLUMN content_id TO content_ids;
ALTER TABLE source ALTER COLUMN content_ids TYPE text[] USING
    CASE content_ids
        WHEN 'contentContainer' THEN ARRAY['contentContainer', 'siteCol']
        ELSE ARRAY[content_ids]
    END;
