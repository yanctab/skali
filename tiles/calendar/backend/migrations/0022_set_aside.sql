-- A pair of games whose Clash or Tight a coach has set aside: it counts for
-- nobody. `set_by` is the user's id only, which stays when the account is
-- deleted (ADR 0016)
CREATE TABLE set_aside (
    one_id   bigint NOT NULL REFERENCES event (id) ON DELETE CASCADE,
    other_id bigint NOT NULL REFERENCES event (id) ON DELETE CASCADE,
    set_by   bigint NOT NULL,
    set_at   timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (one_id, other_id),
    CHECK (one_id < other_id)
);

-- It lapses when either game gets a new time or venue, whatever writes it: a
-- sync, an edit by hand or an accepted request. The row goes, so that a change
-- back does not bring it back
CREATE FUNCTION lapse_set_aside() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    DELETE FROM calendar.set_aside WHERE one_id = NEW.id OR other_id = NEW.id;
    RETURN NEW;
END
$$;

CREATE TRIGGER lapse_set_aside AFTER UPDATE ON event FOR EACH ROW
    WHEN ((OLD.starts_at, OLD.ends_at, OLD.gathers_at, OLD.all_day, OLD.venue)
        IS DISTINCT FROM (NEW.starts_at, NEW.ends_at, NEW.gathers_at, NEW.all_day, NEW.venue))
    EXECUTE FUNCTION lapse_set_aside();
