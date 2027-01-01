-- Whether the handler's last answer to a request has gone to its coaches and
-- requester
ALTER TABLE request ADD COLUMN coaches_sent boolean NOT NULL DEFAULT false;

-- Who has got the last answer, so that sending it again goes to the others
-- only. A new answer empties it.
CREATE TABLE request_told (
    request_id  bigint NOT NULL REFERENCES request ON DELETE CASCADE,
    user_id     bigint NOT NULL REFERENCES skali.users (id),
    PRIMARY KEY (request_id, user_id)
);
