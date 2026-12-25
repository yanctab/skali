-- The one source of the teams, with its settings
CREATE TABLE source (
    -- One row only
    only_one       boolean PRIMARY KEY DEFAULT true CHECK (only_one),
    kind           text NOT NULL CHECK (kind IN ('svenskalag')),
    address        text NOT NULL,
    coach_headings text[] NOT NULL,
    other_headings text[] NOT NULL,
    pause_ms       bigint NOT NULL,
    updated_at     timestamptz NOT NULL DEFAULT now()
);
