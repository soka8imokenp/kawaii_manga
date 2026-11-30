-- Fandub postlari (YouTube kanalidagi "Hamjamiyat" kabi): matn, biriktirilganlar (anime, personaj…), so'rovnoma,
-- layklar va izohlar. Fandub — kawaii-api'da; bu yerda uning ID'si va ro'yxatlar uchun nusxasi (nom, slug, logo, banner).
-- Yozish huquqi — fandub rahbari/moderatori (kawaii-api a'zolari ro'yxati) yoki sayt ma'muriyati.
CREATE TABLE fandub_posts (
    id             BIGSERIAL PRIMARY KEY,
    fandub_id      BIGINT NOT NULL,
    fandub_slug    TEXT NOT NULL,
    fandub_name    TEXT NOT NULL,
    fandub_logo    TEXT,
    fandub_banner  TEXT,
    account_id     UUID NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    body           TEXT NOT NULL CHECK (length(body) BETWEEN 1 AND 20000),
    -- Biriktirilganlar: [{kind, id, name, sub, image, href}] — forum biriktirishlari bilan bir xil shakl
    refs           JSONB NOT NULL DEFAULT '[]',
    pinned         BOOLEAN NOT NULL DEFAULT FALSE,
    likes_count    INT NOT NULL DEFAULT 0,
    comments_count INT NOT NULL DEFAULT 0,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    edited_at      TIMESTAMPTZ,
    deleted_at     TIMESTAMPTZ
);
CREATE INDEX fandub_posts_fandub_idx ON fandub_posts (fandub_id, pinned DESC, id DESC) WHERE deleted_at IS NULL;
CREATE INDEX fandub_posts_recent_idx ON fandub_posts (id DESC) WHERE deleted_at IS NULL;
-- Bir fandubda bitta qadalgan post
CREATE UNIQUE INDEX fandub_posts_pinned_idx ON fandub_posts (fandub_id) WHERE pinned AND deleted_at IS NULL;

CREATE TABLE fandub_post_likes (
    post_id    BIGINT NOT NULL REFERENCES fandub_posts (id) ON DELETE CASCADE,
    account_id UUID NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (post_id, account_id)
);

CREATE TABLE fandub_post_options (
    id          BIGSERIAL PRIMARY KEY,
    post_id     BIGINT NOT NULL REFERENCES fandub_posts (id) ON DELETE CASCADE,
    position    SMALLINT NOT NULL,
    label       TEXT NOT NULL CHECK (length(label) BETWEEN 1 AND 80),
    votes_count INT NOT NULL DEFAULT 0,
    UNIQUE (post_id, position)
);

CREATE TABLE fandub_post_votes (
    post_id    BIGINT NOT NULL REFERENCES fandub_posts (id) ON DELETE CASCADE,
    account_id UUID NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    option_id  BIGINT NOT NULL REFERENCES fandub_post_options (id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (post_id, account_id)
);

-- Izohlar: bir daraja
CREATE TABLE fandub_post_comments (
    id         BIGSERIAL PRIMARY KEY,
    post_id    BIGINT NOT NULL REFERENCES fandub_posts (id) ON DELETE CASCADE,
    account_id UUID NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    body       TEXT NOT NULL CHECK (length(body) BETWEEN 1 AND 8000),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at TIMESTAMPTZ
);
CREATE INDEX fandub_post_comments_post_idx ON fandub_post_comments (post_id, id);

-- Bildirishnoma: yangi post (fandub qo'ng'iroqchasini yoqqanlarga)
ALTER TABLE notifications DROP CONSTRAINT notifications_kind_check;
ALTER TABLE notifications ADD CONSTRAINT notifications_kind_check CHECK (kind IN ('fandub_voice', 'comment_reply', 'system', 'forum_reply', 'fandub_post'));
