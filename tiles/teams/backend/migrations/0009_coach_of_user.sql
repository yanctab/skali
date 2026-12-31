-- A coach who is made of a user has no name of their own: the user's is shown
ALTER TABLE coach ALTER COLUMN name DROP NOT NULL;
ALTER TABLE coach ADD CONSTRAINT coach_name_or_user
    CHECK (name IS NOT NULL OR user_id IS NOT NULL);
