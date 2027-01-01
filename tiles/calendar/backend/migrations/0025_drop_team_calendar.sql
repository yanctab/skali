-- The Team calendar is gone, and with it what was stored for its tile. Nothing
-- is carried over to the Club calendar.
DELETE FROM calendar.saved_filter WHERE tile_id = 'team-calendar';
DELETE FROM skali.tile_grants WHERE tile_id = 'team-calendar';
DELETE FROM skali.tile_settings WHERE tile_id = 'team-calendar';
