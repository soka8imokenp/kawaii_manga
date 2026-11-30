-- Sevimlilarga studiya ham qo'shiladi
ALTER TABLE favorites DROP CONSTRAINT favorites_kind_check;
ALTER TABLE favorites ADD CONSTRAINT favorites_kind_check CHECK (kind IN ('title', 'character', 'studio'));
