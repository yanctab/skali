-- Empty until a subject is saved, which means the default of the language in force
ALTER TABLE post_mail_settings ALTER COLUMN subject_template DROP NOT NULL;
