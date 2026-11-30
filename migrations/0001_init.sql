-- Kawaii Manga (manga.kawaii.uz) o'z bazasi: foydalanuvchi faoliyati. Anime ma'lumoti — kawaii-api'da (yagona manba),
-- akkaunt — kawaii-id'da: bu yerda faqat ularning ID'lari (title_id, character_id, fandub_id — kawaii-api; account_id —
-- Kawaii ID UUID). Tashqi ID'larga FOREIGN KEY yo'q (boshqa baza).

-- Mualliflar: izoh/sharh yozilganda JWT'dan nusxa (ism, avatar, daraja) — ro'yxatlarda tez ko'rsatish uchun.
-- Asl manba — kawaii-id; har kirishda yangilanadi.
CREATE TABLE accounts (
    id         UUID PRIMARY KEY,
    username   TEXT NOT NULL DEFAULT '',
    name       TEXT NOT NULL DEFAULT '',
    avatar     TEXT,
    level      INT NOT NULL DEFAULT 0,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Saqlanganlar (keyin ko'raman) va sevimlilar (anime yoki personaj)
CREATE TABLE saved_titles (
    account_id UUID NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    title_id   BIGINT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (account_id, title_id)
);
CREATE INDEX saved_titles_title_idx ON saved_titles (title_id);

CREATE TABLE favorites (
    account_id UUID NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    kind       TEXT NOT NULL CHECK (kind IN ('title', 'character')),
    ref_id     BIGINT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (account_id, kind, ref_id)
);
CREATE INDEX favorites_ref_idx ON favorites (kind, ref_id);

-- Mashhurlik: anime sahifasi kunlik ko'rishlar soni (bir foydalanuvchi/brauzer kuniga bir marta)
CREATE TABLE title_views (
    title_id BIGINT NOT NULL,
    day      DATE NOT NULL,
    views    INT NOT NULL DEFAULT 0,
    PRIMARY KEY (title_id, day)
);
CREATE INDEX title_views_day_idx ON title_views (day);

-- Izohlar: anime yoki uning epizodiga; javoblar bir daraja (parent_id)
CREATE TABLE comments (
    id            BIGSERIAL PRIMARY KEY,
    title_id      BIGINT NOT NULL,
    episode_id    BIGINT,
    account_id    UUID NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    parent_id     BIGINT REFERENCES comments (id) ON DELETE CASCADE,
    body          TEXT NOT NULL CHECK (length(body) BETWEEN 1 AND 4000),
    spoiler       BOOLEAN NOT NULL DEFAULT FALSE,
    likes_count   INT NOT NULL DEFAULT 0,
    replies_count INT NOT NULL DEFAULT 0,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    edited_at     TIMESTAMPTZ,
    deleted_at    TIMESTAMPTZ
);
CREATE INDEX comments_title_idx ON comments (title_id, id DESC) WHERE parent_id IS NULL;
CREATE INDEX comments_parent_idx ON comments (parent_id, id);

CREATE TABLE comment_likes (
    comment_id BIGINT NOT NULL REFERENCES comments (id) ON DELETE CASCADE,
    account_id UUID NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (comment_id, account_id)
);

-- Sharhlar: baho (1–10) va nega shu baho; har kim har animega bitta
CREATE TABLE reviews (
    id          BIGSERIAL PRIMARY KEY,
    title_id    BIGINT NOT NULL,
    account_id  UUID NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    score       SMALLINT NOT NULL CHECK (score BETWEEN 1 AND 10),
    body        TEXT NOT NULL CHECK (length(body) BETWEEN 1 AND 8000),
    spoiler     BOOLEAN NOT NULL DEFAULT FALSE,
    likes_count INT NOT NULL DEFAULT 0,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (title_id, account_id)
);
CREATE INDEX reviews_title_idx ON reviews (title_id, id DESC);
CREATE INDEX reviews_recent_idx ON reviews (id DESC);

CREATE TABLE review_likes (
    review_id  BIGINT NOT NULL REFERENCES reviews (id) ON DELETE CASCADE,
    account_id UUID NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (review_id, account_id)
);

-- Taqrizlar (uzun maqola) — hozircha faqat tuzilma, sayt hali ishlatmaydi
CREATE TABLE articles (
    id             BIGSERIAL PRIMARY KEY,
    title_id       BIGINT NOT NULL,
    account_id     UUID NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    headline       TEXT NOT NULL CHECK (length(headline) BETWEEN 3 AND 200),
    body           TEXT NOT NULL,
    sentiment      SMALLINT NOT NULL DEFAULT 0 CHECK (sentiment BETWEEN -1 AND 1),
    status         TEXT NOT NULL DEFAULT 'published' CHECK (status IN ('draft', 'published', 'hidden')),
    likes_count    INT NOT NULL DEFAULT 0,
    comments_count INT NOT NULL DEFAULT 0,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at     TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX articles_title_idx ON articles (title_id, id DESC);

CREATE TABLE article_likes (
    article_id BIGINT NOT NULL REFERENCES articles (id) ON DELETE CASCADE,
    account_id UUID NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    PRIMARY KEY (article_id, account_id)
);

-- Forum — hozircha faqat tuzilma (dizayn o'zgaradi, keyin ulanadi)
CREATE TABLE forum_categories (
    id          SERIAL PRIMARY KEY,
    slug        TEXT NOT NULL UNIQUE,
    name        TEXT NOT NULL,
    description TEXT,
    sort        INT NOT NULL DEFAULT 0
);

CREATE TABLE forum_topics (
    id            BIGSERIAL PRIMARY KEY,
    category_id   INT REFERENCES forum_categories (id) ON DELETE SET NULL,
    title_id      BIGINT,                 -- anime mavzusi bo'lsa
    account_id    UUID NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    subject       TEXT NOT NULL CHECK (length(subject) BETWEEN 3 AND 200),
    kind          TEXT NOT NULL DEFAULT 'discussion' CHECK (kind IN ('discussion', 'question', 'theory', 'news')),
    pinned        BOOLEAN NOT NULL DEFAULT FALSE,
    locked        BOOLEAN NOT NULL DEFAULT FALSE,
    posts_count   INT NOT NULL DEFAULT 0,
    views_count   INT NOT NULL DEFAULT 0,
    last_post_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX forum_topics_last_idx ON forum_topics (category_id, pinned DESC, last_post_at DESC);
CREATE INDEX forum_topics_title_idx ON forum_topics (title_id, last_post_at DESC);

CREATE TABLE forum_posts (
    id          BIGSERIAL PRIMARY KEY,
    topic_id    BIGINT NOT NULL REFERENCES forum_topics (id) ON DELETE CASCADE,
    account_id  UUID NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    reply_to    BIGINT REFERENCES forum_posts (id) ON DELETE SET NULL,
    body        TEXT NOT NULL CHECK (length(body) BETWEEN 1 AND 10000),
    likes_count INT NOT NULL DEFAULT 0,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    edited_at   TIMESTAMPTZ,
    deleted_at  TIMESTAMPTZ
);
CREATE INDEX forum_posts_topic_idx ON forum_posts (topic_id, id);

CREATE TABLE forum_post_likes (
    post_id    BIGINT NOT NULL REFERENCES forum_posts (id) ON DELETE CASCADE,
    account_id UUID NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    PRIMARY KEY (post_id, account_id)
);

-- Fandub "qo'ng'iroqcha"si: obuna (kawaii-api'da) + shu yerda bildirishnoma yoqilgan
CREATE TABLE fandub_bells (
    account_id UUID NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    fandub_id  BIGINT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (account_id, fandub_id)
);
CREATE INDEX fandub_bells_fandub_idx ON fandub_bells (fandub_id);

-- Bildirishnomalar. `ref` — bir voqea bir odamga bir marta (kuzatuvchi qayta ishlasa ham takrorlanmaydi)
CREATE TABLE notifications (
    id         BIGSERIAL PRIMARY KEY,
    account_id UUID NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    kind       TEXT NOT NULL CHECK (kind IN ('fandub_voice', 'comment_reply', 'system')),
    ref        TEXT NOT NULL,
    data       JSONB NOT NULL DEFAULT '{}',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    read_at    TIMESTAMPTZ,
    UNIQUE (account_id, kind, ref)
);
CREATE INDEX notifications_account_idx ON notifications (account_id, id DESC);
CREATE INDEX notifications_unread_idx ON notifications (account_id) WHERE read_at IS NULL;

-- Fon ishlari holati (masalan kawaii-api `/voices/recent` kursori)
CREATE TABLE worker_state (
    key        TEXT PRIMARY KEY,
    value      BIGINT NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
