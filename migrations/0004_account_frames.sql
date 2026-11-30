-- Muallif ramkasi (Kawaii ID: taqilgan FRAME yoki rank dizayni) — izoh/sharhlarda avatar ustida ko'rsatiladi.
-- `frame_wide` — keng ramka (avatardan 160%, oddiy — 132%).
ALTER TABLE accounts ADD COLUMN frame TEXT, ADD COLUMN frame_wide BOOLEAN NOT NULL DEFAULT FALSE;
