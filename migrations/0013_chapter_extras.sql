-- Bir bobni bir nechta jamoa tarjima qilishi mumkin (o'quvchida — jamoa tablari): raqam jamoa ichida takrorlanmaydi.
ALTER TABLE chapters DROP CONSTRAINT chapters_title_id_number_key;
CREATE UNIQUE INDEX chapters_title_number_team_idx ON chapters (title_id, number, COALESCE(team, ''));

-- Bob oxirida: jamoaga "Rahmat" va tarjimaga baho (1–5)
CREATE TABLE chapter_thanks (
    account_id UUID NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    chapter_id BIGINT NOT NULL REFERENCES chapters (id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (account_id, chapter_id)
);
CREATE INDEX chapter_thanks_chapter_idx ON chapter_thanks (chapter_id);

CREATE TABLE chapter_ratings (
    account_id UUID NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    chapter_id BIGINT NOT NULL REFERENCES chapters (id) ON DELETE CASCADE,
    score      SMALLINT NOT NULL CHECK (score BETWEEN 1 AND 5),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (account_id, chapter_id)
);
CREATE INDEX chapter_ratings_chapter_idx ON chapter_ratings (chapter_id);

-- Eslatmalar: foydalanuvchining o'zi uchun, sahifaga bog'langan (200 belgigacha)
CREATE TABLE chapter_notes (
    id         BIGSERIAL PRIMARY KEY,
    account_id UUID NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    chapter_id BIGINT NOT NULL REFERENCES chapters (id) ON DELETE CASCADE,
    page       INT NOT NULL CHECK (page >= 1),
    body       TEXT NOT NULL CHECK (char_length(body) BETWEEN 1 AND 200),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX chapter_notes_owner_idx ON chapter_notes (account_id, chapter_id);

-- Bob haqida shikoyat (moderatorlar ko'radi)
CREATE TABLE chapter_reports (
    id         BIGSERIAL PRIMARY KEY,
    account_id UUID NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    chapter_id BIGINT NOT NULL REFERENCES chapters (id) ON DELETE CASCADE,
    reason     TEXT NOT NULL CHECK (reason IN ('duplicate', 'pages_repeat', 'missing_images', 'untranslated', 'wrong_order')),
    body       TEXT NOT NULL CHECK (char_length(body) BETWEEN 1 AND 1000),
    resolved   BOOLEAN NOT NULL DEFAULT false,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX chapter_reports_open_idx ON chapter_reports (created_at) WHERE NOT resolved;
