-- Add migration script here
-- Keeps `updated_at` current on every UPDATE, whatever code runs the query.
CREATE FUNCTION set_updated_at() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    NEW.updated_at = now();
    RETURN NEW;
END;
$$;

CREATE TABLE tags (
    id         uuid        PRIMARY KEY,
    slug       text        NOT NULL UNIQUE                     -- used in URLs: /blog?tag=rust
               CHECK (slug ~ '^[a-z0-9]+(-[a-z0-9]+)*$' AND length(slug) <= 50),
    name       text        NOT NULL CHECK (length(name) BETWEEN 1 AND 50), -- shown to readers: "Rust"
    created_at timestamptz NOT NULL DEFAULT now()
);