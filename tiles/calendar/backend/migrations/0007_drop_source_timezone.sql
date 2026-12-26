-- A source has no timezone of its own: its feed's local times are read in
-- skali's (ADR 0030)
UPDATE calendar.source SET settings = settings - 'timezone';
