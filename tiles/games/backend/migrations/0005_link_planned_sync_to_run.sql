-- The run that settled a planned sync; none until a tick has synced for it
ALTER TABLE planned_sync
    ADD COLUMN run_id bigint REFERENCES run ON DELETE SET NULL;
