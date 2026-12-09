-- Add migration script here

CREATE TABLE projects (
    id               uuid        PRIMARY KEY,
    slug             text        NOT NULL UNIQUE               -- /projects/:slug
                     CHECK (slug ~ '^[a-z0-9]+(-[a-z0-9]+)*$' AND length(slug) <= 100),
    title            text        NOT NULL CHECK (length(title) BETWEEN 1 AND 200),
    summary          text        NOT NULL CHECK (length(summary) <= 500),
    body_md          text        NOT NULL,                     -- the case study, Markdown
    repo_url         text        CHECK (repo_url ~ '^https://'),
    live_url         text        CHECK (live_url ~ '^https://'),
    cover_image_path text,
    featured         boolean     NOT NULL DEFAULT false,       -- shown on the home page
    sort_order       integer     NOT NULL DEFAULT 0,           -- lower comes first; set by hand in admin
    status           text        NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'published')),
    published_at     timestamptz,
    created_at       timestamptz NOT NULL DEFAULT now(),
    updated_at       timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT projects_published_has_date CHECK (status = 'draft' OR published_at IS NOT NULL)
);

-- The public project list, in the order chosen in admin.
CREATE INDEX projects_published_idx ON projects (sort_order, published_at DESC) WHERE status = 'published';

CREATE TRIGGER projects_set_updated_at BEFORE UPDATE ON projects
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();


CREATE TABLE project_tags (
    project_id uuid NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    tag_id     uuid NOT NULL REFERENCES tags (id) ON DELETE CASCADE,
    PRIMARY KEY (project_id, tag_id)
);
CREATE INDEX project_tags_tag_idx ON project_tags (tag_id);