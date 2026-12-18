-- Add migration script here
CREATE TABLE heartbeat (
    id smallint PRIMARY KEY CHECK(id = 1),
    beat_at timestamptz NOT NULL DEFAULT NOW()
);