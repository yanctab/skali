-- The dates a season is planned to sync on
CREATE TABLE planned_sync (
    season_id bigint NOT NULL REFERENCES season ON DELETE CASCADE,
    date      date NOT NULL,
    status    text NOT NULL DEFAULT 'planned' CHECK (status IN ('planned', 'done', 'failed')),
    PRIMARY KEY (season_id, date)
);
