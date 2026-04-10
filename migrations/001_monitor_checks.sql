CREATE TABLE IF NOT EXISTS monitor_checks (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    check_name  TEXT NOT NULL,
    check_type  TEXT NOT NULL,
    status      TEXT NOT NULL,
    severity    TEXT NOT NULL,
    message     TEXT NOT NULL DEFAULT '',
    raw_value   TEXT,
    checked_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_monitor_checks_checked_at ON monitor_checks (checked_at DESC);
CREATE INDEX IF NOT EXISTS idx_monitor_checks_name ON monitor_checks (check_name);
