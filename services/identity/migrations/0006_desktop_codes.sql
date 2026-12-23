-- Sign-in of the desktop app (CONTRACT.md §18): the browser's session hands
-- a one-time code to the app over a loopback redirect, and the app redeems
-- it with the verifier its challenge was made from. Only the keyed hash of
-- the code is stored; redeeming deletes the row whether or not the verifier
-- is right, so a code is tried once.

CREATE TABLE IF NOT EXISTS desktop_codes (
    code_hash  bytea PRIMARY KEY,
    session_id uuid NOT NULL REFERENCES sessions (id) ON DELETE CASCADE,
    challenge  text NOT NULL,
    expires_at timestamptz NOT NULL
);
