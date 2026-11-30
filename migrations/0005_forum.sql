-- Forum: bo'limlar (slug — kodda, `views::forum::BOARDS`), mavzu shakllari (muhokama, savol, so'rovnoma, e'lon),
-- javoblar, layklar, so'rovnoma ovozlari, kuzatish, shikoyatlar va Arena ovozlari.
-- 0001 dagi forum jadvallari faqat tuzilma edi (kod ularga yozmagan, bo'sh) — yangi dizayn uchun qayta yaratiladi.
DROP TABLE IF EXISTS forum_post_likes, forum_posts, forum_topics, forum_categories;

CREATE TABLE forum_topics (
    id              BIGSERIAL PRIMARY KEY,
    board           TEXT NOT NULL CHECK (board IN ('discussion', 'spoiler', 'versus', 'recommendations', 'manga', 'dubbing',
                                                   'events', 'creative', 'offtop', 'news', 'feedback')),
    format          TEXT NOT NULL DEFAULT 'talk' CHECK (format IN ('talk', 'question', 'poll', 'announce')),
    account_id      UUID NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    -- Biriktirilgan anime (kawaii-api ID) va nomi nusxasi — ro'yxatda API'ni so'ramaslik uchun
    title_id        BIGINT,
    title_name      TEXT,
    subject         TEXT NOT NULL CHECK (length(subject) BETWEEN 5 AND 120),
    spoiler         BOOLEAN NOT NULL DEFAULT FALSE,
    pinned          BOOLEAN NOT NULL DEFAULT FALSE,
    locked          BOOLEAN NOT NULL DEFAULT FALSE,
    -- Savolda: eng yaxshi javob (forum_posts.id; FK pastda)
    solved_post_id  BIGINT,
    -- Javoblar soni (muallifning birinchi posti hisobga kirmaydi)
    replies_count   INT NOT NULL DEFAULT 0,
    views_count     INT NOT NULL DEFAULT 0,
    last_post_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_account_id UUID REFERENCES accounts (id) ON DELETE SET NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at      TIMESTAMPTZ
);
CREATE INDEX forum_topics_last_idx ON forum_topics (pinned DESC, last_post_at DESC) WHERE deleted_at IS NULL;
CREATE INDEX forum_topics_board_idx ON forum_topics (board, pinned DESC, last_post_at DESC) WHERE deleted_at IS NULL;
CREATE INDEX forum_topics_title_idx ON forum_topics (title_id, last_post_at DESC) WHERE deleted_at IS NULL AND title_id IS NOT NULL;
CREATE INDEX forum_topics_account_idx ON forum_topics (account_id);

-- Postlar: mavzu muallifining birinchi posti (`is_op`) ham shu yerda — layk, iqtibos, shikoyat hammasida bir xil
CREATE TABLE forum_posts (
    id          BIGSERIAL PRIMARY KEY,
    topic_id    BIGINT NOT NULL REFERENCES forum_topics (id) ON DELETE CASCADE,
    account_id  UUID NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    is_op       BOOLEAN NOT NULL DEFAULT FALSE,
    reply_to    BIGINT REFERENCES forum_posts (id) ON DELETE SET NULL,
    body        TEXT NOT NULL CHECK (length(body) BETWEEN 1 AND 40000),
    likes_count INT NOT NULL DEFAULT 0,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    edited_at   TIMESTAMPTZ,
    deleted_at  TIMESTAMPTZ
);
CREATE INDEX forum_posts_topic_idx ON forum_posts (topic_id, id);
CREATE INDEX forum_posts_account_idx ON forum_posts (account_id);
CREATE UNIQUE INDEX forum_posts_op_idx ON forum_posts (topic_id) WHERE is_op;
ALTER TABLE forum_topics ADD CONSTRAINT forum_topics_solved_fk FOREIGN KEY (solved_post_id) REFERENCES forum_posts (id) ON DELETE SET NULL;

CREATE TABLE forum_post_likes (
    post_id    BIGINT NOT NULL REFERENCES forum_posts (id) ON DELETE CASCADE,
    account_id UUID NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (post_id, account_id)
);

-- So'rovnoma: 2–6 variant, har kim bitta ovoz (o'zgartirsa bo'ladi)
CREATE TABLE forum_poll_options (
    id          BIGSERIAL PRIMARY KEY,
    topic_id    BIGINT NOT NULL REFERENCES forum_topics (id) ON DELETE CASCADE,
    position    SMALLINT NOT NULL,
    label       TEXT NOT NULL CHECK (length(label) BETWEEN 1 AND 80),
    votes_count INT NOT NULL DEFAULT 0,
    UNIQUE (topic_id, position)
);

CREATE TABLE forum_poll_votes (
    topic_id   BIGINT NOT NULL REFERENCES forum_topics (id) ON DELETE CASCADE,
    account_id UUID NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    option_id  BIGINT NOT NULL REFERENCES forum_poll_options (id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (topic_id, account_id)
);

-- Kuzatish: yangi javoblar bildirishnomada (muallif o'z mavzusini avtomatik kuzatadi)
CREATE TABLE forum_follows (
    topic_id   BIGINT NOT NULL REFERENCES forum_topics (id) ON DELETE CASCADE,
    account_id UUID NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (topic_id, account_id)
);
CREATE INDEX forum_follows_account_idx ON forum_follows (account_id);

-- Shikoyatlar: bir post — bir odamdan bitta; moderator ko'rib chiqqach `resolved_at`
CREATE TABLE forum_reports (
    id          BIGSERIAL PRIMARY KEY,
    post_id     BIGINT NOT NULL REFERENCES forum_posts (id) ON DELETE CASCADE,
    account_id  UUID NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    reason      TEXT NOT NULL CHECK (reason IN ('insult', 'spoiler', 'spam', 'offtopic', 'other')),
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    resolved_at TIMESTAMPTZ,
    UNIQUE (post_id, account_id)
);
CREATE INDEX forum_reports_open_idx ON forum_reports (created_at DESC) WHERE resolved_at IS NULL;

-- Arena: ovoz berish (tadbir, nominatsiya yoki juftlik kaliti, tanlangan nomzod kaliti). Bir kalitga — bitta ovoz.
CREATE TABLE arena_votes (
    contest    TEXT NOT NULL,
    slot       TEXT NOT NULL,
    account_id UUID NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    choice     TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (contest, slot, account_id)
);
CREATE INDEX arena_votes_slot_idx ON arena_votes (contest, slot, choice);

-- Bildirishnomalar: forumdagi javob (mavzu muallifi va kuzatuvchilarga)
ALTER TABLE notifications DROP CONSTRAINT notifications_kind_check;
ALTER TABLE notifications ADD CONSTRAINT notifications_kind_check CHECK (kind IN ('fandub_voice', 'comment_reply', 'system', 'forum_reply'));
