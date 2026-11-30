-- Studiyalarga izohlar: anime va yangilik izohlari bilan bitta jadval. Izoh faqat bittasiga tegishli.
ALTER TABLE comments ADD COLUMN studio_id BIGINT;
ALTER TABLE comments DROP CONSTRAINT comments_subject_check;
ALTER TABLE comments ADD CONSTRAINT comments_subject_check CHECK (num_nonnulls(title_id, news_id, studio_id) = 1);
CREATE INDEX comments_studio_idx ON comments (studio_id, id DESC) WHERE parent_id IS NULL AND studio_id IS NOT NULL;
