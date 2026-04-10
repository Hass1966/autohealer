# AutoHealer

Self-healing monitoring service with 5-layer recovery: health checks → known fixes → LLM-powered fixes → notifications → dashboard API.

## Quick Start

```bash
cp .env.example .env
# Edit .env with your DATABASE_URL
cargo build --release
./target/release/autohealer
```

## Configuration

All behavior is defined in `config.toml`:
- **Services**: systemd units to monitor with optional health URLs
- **Data checks**: SQL count queries and HTTP JSON checks
- **Resources**: disk, RAM, CPU thresholds
- **Known fixes**: pattern-matched commands with cooldowns

## API Endpoints

| Endpoint | Description |
|---|---|
| `GET /health` | Health check |
| `GET /api/status` | Full system status |
| `GET /api/alerts?limit=50&severity=critical` | Paginated alerts |
| `GET /api/checks/latest` | Latest check cycle |
| `GET /api/fixes/recent?limit=20` | Recent fix attempts |

## Systemd Installation

```bash
sudo cp autohealer.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now autohealer
```

## Architecture

1. **Layer 1 — Checks**: systemctl, HTTP health, SQL counts, /proc resources
2. **Layer 2 — Known Fixes**: config-driven commands with cooldown enforcement
3. **Layer 3 — LLM Fixes**: Ollama-powered diagnosis and repair (opt-in)
4. **Layer 4 — Alerts**: DB records + JSON files in ~/alerts/
5. **Layer 5 — Dashboard**: REST API for monitoring UIs
