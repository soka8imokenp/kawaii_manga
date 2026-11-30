-- Yangiliklarga izohlar: anime izohlari bilan bitta jadval (layklar, javoblar, o'chirish, bildirishnomalar umumiy).
-- Izoh yo animega (`title_id`), yo yangilikka (`news_id`, masalan "n1") tegishli — ikkalasidan bittasi.
ALTER TABLE comments ALTER COLUMN title_id DROP NOT NULL;
ALTER TABLE comments ADD COLUMN news_id TEXT;
ALTER TABLE comments ADD CONSTRAINT comments_subject_check CHECK ((title_id IS NULL) <> (news_id IS NULL));
CREATE INDEX comments_news_idx ON comments (news_id, id DESC) WHERE parent_id IS NULL AND news_id IS NOT NULL;
