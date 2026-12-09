-- Add migration script here
CREATE TABLE posts (
    id               uuid        PRIMARY KEY,
    slug             text        NOT NULL UNIQUE               -- /blog/:slug
                     CHECK (slug ~ '^[a-z0-9]+(-[a-z0-9]+)*$' AND length(slug) <= 100),
    title            text        NOT NULL CHECK (length(title) BETWEEN 1 AND 200),
    summary          text        NOT NULL CHECK (length(summary) <= 500), -- list cards + Open Graph description
    body_md          text        NOT NULL,                     -- Markdown
    cover_image_path text,                                     -- e.g. 'posts/cover-1.png'; NULL = no cover
    status           text        NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'published')),
    published_at     timestamptz,                              -- set when first published
    created_at       timestamptz NOT NULL DEFAULT now(),
    updated_at       timestamptz NOT NULL DEFAULT now(),
    -- A published post always has a publish date.
    CONSTRAINT posts_published_has_date CHECK (status = 'draft' OR published_at IS NOT NULL)
);

-- The public blog list: newest published first. Partial index, so drafts don't bloat it.
CREATE INDEX posts_published_idx ON posts (published_at DESC) WHERE status = 'published';

CREATE TRIGGER posts_set_updated_at BEFORE UPDATE ON posts
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- Many-to-many links. Deleting a post, project or tag removes its links too.
-- The primary key (post_id, tag_id) also serves "tags of a post";
-- the extra index serves "posts with this tag".
CREATE TABLE post_tags (
    post_id uuid NOT NULL REFERENCES posts (id) ON DELETE CASCADE,
    tag_id  uuid NOT NULL REFERENCES tags (id) ON DELETE CASCADE,
    PRIMARY KEY (post_id, tag_id)
);

CREATE INDEX post_tags_tag_idx ON post_tags (tag_id);