-- The colour of each team of the calendar, a number of the kit's sixteen team
-- colours. A team is given one when it is first seen and keeps it, also while
-- it has no event.
CREATE TABLE team_colour (
    team    text PRIMARY KEY,
    colour  smallint NOT NULL CHECK (colour BETWEEN 1 AND 16)
);

-- The teams there already are, by name
INSERT INTO team_colour (team, colour)
SELECT team, (row_number() OVER (ORDER BY team) - 1) % 16 + 1
FROM (SELECT DISTINCT team FROM event WHERE team <> '') AS teams;
