-- The weekends the weekend post has been mailed for. The row is what keeps a
-- weekend from being mailed twice, also by two ticks at once
CREATE TABLE post_sending (
    saturday date PRIMARY KEY,
    at       timestamptz NOT NULL DEFAULT now()
);
