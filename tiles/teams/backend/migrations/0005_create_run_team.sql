-- What a run changed or found, team by team
CREATE TABLE run_team (
    run_id  bigint NOT NULL REFERENCES run (id) ON DELETE CASCADE,
    team_id bigint NOT NULL REFERENCES team (id) ON DELETE CASCADE,
    kind    text NOT NULL CHECK (kind IN
                ('added', 'updated', 'without_coaches', 'lost_coaches', 'lost_practices')),
    PRIMARY KEY (run_id, team_id, kind)
);
