-- The weekend post's settings have a tile of their own: whoever holds
-- calendar-admin gets it too, so that existing grants keep working.
-- Module migrations run before the tiles of the build are recorded.
INSERT INTO skali.tile_settings (tile_id) VALUES ('weekend-post-admin') ON CONFLICT DO NOTHING;

INSERT INTO skali.tile_grants (tile_id, grantee_kind, group_id, user_id)
SELECT 'weekend-post-admin', grantee_kind, group_id, user_id
FROM skali.tile_grants
WHERE tile_id = 'calendar-admin'
ON CONFLICT DO NOTHING;
