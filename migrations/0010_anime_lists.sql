-- Anime ro'yxatlari (profil): har anime bitta holatda — ko'ryapman, rejada, ko'rildi, kechiktirilgan, tashlandi,
-- qayta ko'ryapman. "Saqlash" (saved_titles) = "Rejada": ikkalasi bir-biriga mos turadi (`lists::set_status`).
-- `info` — ro'yxatda ko'rsatish uchun nom/rasm/tur/janrlar nusxasi (kawaii-api'ni har safar so'ramaslik uchun),
-- holat o'zgarganda yangilanadi.
CREATE TABLE anime_lists (
    account_id UUID NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    title_id   BIGINT NOT NULL,
    status     TEXT NOT NULL CHECK (status IN ('watching', 'planned', 'completed', 'on_hold', 'dropped', 'rewatching')),
    rewatches  INT NOT NULL DEFAULT 0 CHECK (rewatches >= 0),
    info       JSONB NOT NULL DEFAULT '{}',
    added_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (account_id, title_id)
);
CREATE INDEX anime_lists_account_idx ON anime_lists (account_id, status, updated_at DESC);

-- Avval saqlanganlar — "Rejada" (nusxa ma'lumoti keyin, ro'yxat ochilganda to'ldiriladi)
INSERT INTO anime_lists (account_id, title_id, status, added_at, updated_at)
SELECT account_id, title_id, 'planned', created_at, created_at FROM saved_titles
ON CONFLICT DO NOTHING;
