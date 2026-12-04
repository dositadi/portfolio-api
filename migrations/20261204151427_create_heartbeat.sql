-- Add migration script here
CREATE TABLE heartbeat (
    id smallint PRIMARY KEY CHECK (id = 1), -- only row one may exist
    beat_at timestamptz NOT NULL
);