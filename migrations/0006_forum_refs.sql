-- Mavzu nima haqida: kawaii-api'dagi anime, manga, personaj, studiya yoki fandub (5 tagacha). Nom, rasm va havola —
-- yozilgan paytdagi nusxa (ro'yxatlarda API'ni so'ramaslik uchun). `ref` — kawaii-api ID'si.
CREATE TABLE forum_topic_refs (
    topic_id BIGINT NOT NULL REFERENCES forum_topics (id) ON DELETE CASCADE,
    position SMALLINT NOT NULL,
    kind     TEXT NOT NULL CHECK (kind IN ('anime', 'manga', 'character', 'studio', 'fandub')),
    ref      BIGINT NOT NULL,
    name     TEXT NOT NULL,
    sub      TEXT NOT NULL DEFAULT '',
    image    TEXT,
    href     TEXT NOT NULL,
    PRIMARY KEY (topic_id, position),
    UNIQUE (topic_id, kind, ref)
);
CREATE INDEX forum_topic_refs_ref_idx ON forum_topic_refs (kind, ref);
