-- The templates of the weekend post's text. Empty until saved: the program
-- has the defaults.
ALTER TABLE post_settings
    ADD COLUMN post_template text,
    ADD COLUMN line_template text,
    ADD COLUMN day_template text;
