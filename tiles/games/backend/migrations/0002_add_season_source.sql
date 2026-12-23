-- Both empty until an admin has chosen the source
ALTER TABLE season
    ADD COLUMN source_kind     text CHECK (source_kind IN ('svenskalag')),
    ADD COLUMN source_settings jsonb,
    ADD CHECK ((source_kind IS NULL) = (source_settings IS NULL));
