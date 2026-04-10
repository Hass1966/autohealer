CREATE TABLE IF NOT EXISTS fix_attempts (
    id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    check_id      UUID NOT NULL REFERENCES monitor_checks(id),
    anomaly       TEXT NOT NULL,
    fix_source    TEXT NOT NULL,
    commands_run  TEXT NOT NULL DEFAULT '',
    stdout        TEXT NOT NULL DEFAULT '',
    stderr        TEXT NOT NULL DEFAULT '',
    outcome       TEXT NOT NULL,
    duration_ms   BIGINT NOT NULL DEFAULT 0,
    attempted_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_fix_attempts_attempted_at ON fix_attempts (attempted_at DESC);
CREATE INDEX IF NOT EXISTS idx_fix_attempts_anomaly ON fix_attempts (anomaly);
