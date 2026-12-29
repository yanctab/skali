-- The team of the `teams` module that an admin chose for a team of the
-- calendar, or none: a null `team_id` is "No team", unpaired by hand. A
-- calendar team without a row is paired by its name. There is no key to
-- `teams`: an id that is no longer there pairs with nothing, not by the name
-- either (ADR 0036 §5).
CREATE TABLE team_pair (
    team     text PRIMARY KEY,
    team_id  bigint
);
