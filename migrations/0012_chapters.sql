-- Boblar: manga/manhwa sahifalari (rasmlar — R2, `pages` dagi havolalar) yoki ranobe matni (`body`, tozalangan HTML).
-- Bob raqami kasr bo'lishi mumkin (110.5 — qo'shimcha bob). Jamoa — tarjimon jamoasi nomi (jamoalar jadvali keyin).
-- Bob izohlari — `comments.episode_id` = `chapters.id` (izohlar jadvali umumiy).
CREATE TABLE chapters (
    id         BIGSERIAL PRIMARY KEY,
    title_id   BIGINT NOT NULL,
    number     DOUBLE PRECISION NOT NULL CHECK (number >= 0),
    volume     INT CHECK (volume > 0),
    name       TEXT,
    team       TEXT,
    pages      JSONB NOT NULL DEFAULT '[]',
    body       TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (title_id, number)
);
CREATE INDEX chapters_title_idx ON chapters (title_id, number);
