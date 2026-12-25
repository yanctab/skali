-- The teams a run delisted, and those it found back on the list
ALTER TABLE run ADD COLUMN delisted bigint NOT NULL DEFAULT 0;
ALTER TABLE run ADD COLUMN returned bigint NOT NULL DEFAULT 0;
ALTER TABLE run_team DROP CONSTRAINT run_team_kind_check;
ALTER TABLE run_team ADD CONSTRAINT run_team_kind_check CHECK (kind IN
    ('added', 'updated', 'delisted', 'returned', 'without_coaches', 'lost_coaches',
     'lost_practices'));
