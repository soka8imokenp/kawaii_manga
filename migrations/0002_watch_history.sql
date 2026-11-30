-- Tomosha tarixi (Kawaii ID bilan — hamma qurilmada bir xil): har epizod bitta qator, qayerda to'xtagani bilan.
-- Ko'rsatish uchun nom/rasm nusxasi (`info`) — bosh sahifa kawaii-api'ni har safar so'ramasin.
CREATE TABLE watch_history (
    account_id UUID NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    episode_id BIGINT NOT NULL,
    title_id   BIGINT NOT NULL,
    position   INT NOT NULL DEFAULT 0,
    duration   INT NOT NULL DEFAULT 0,
    info       JSONB NOT NULL DEFAULT '{}',
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (account_id, episode_id)
);
CREATE INDEX watch_history_recent_idx ON watch_history (account_id, updated_at DESC);
