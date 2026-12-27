---
name: taiwan-dengue-heat
description: Check Taiwan dengue fever confirmed cases by county/township with trends, time series, indicator dashboard, CWA heat warnings and NCDR heat alerts, plus prevention guidance and CSV export. Use when asked about dengue in Taiwan, local/imported cases, heat warnings or heat injury risk.
---

# Taiwan Dengue & Heat Warning / 台灣登革熱與熱傷害預警

Creator: HHHuang. License: MIT. Unofficial tool, not medical advice.

## Start
```bash
export CWA_API_KEY=your_key_here   # optional; heat section is unknown without it
cargo run --release        # http://127.0.0.1:8935
```

## API (see docs/API.md)
- `GET /api/dengue` cached (10 min) county summary + townships + serotypes
- `POST /api/refresh` force a fresh CDC fetch
- `GET /api/trend`, `GET /api/trend?county=<county>` monthly/weekly trends
- `GET /api/timeseries` catalog of 75 daily/weekly/monthly series;
  `?series=<id>` one series with statistics; `/api/timeseries.csv?series=<id>` CSV
- `GET /api/indicators` local indicator dashboard (not official alerts)
- `GET /api/heat` CWA heat warning/index (needs `CWA_API_KEY`)
- `GET /api/ncdr` NCDR feed filtered to heat categories (keyless)
- `GET /api/guidance` prevention guidance and heat levels
- `GET /api/subscriptions`, `POST /api/subscriptions` (demo rules)
- `GET /api/export.csv`, `?type=trend`, `?type=townships`

```bash
curl -s http://127.0.0.1:8935/api/dengue
```

## Limits / 安全
- Unknown is never safe; no key or a failed fetch means cannot judge.
  No local cases recorded never means no transmission risk.
- Case-level columns (village/statistical area/coordinates/gender/age) are
  dropped at parse time; only county/township aggregates are served.
- County attention is a local heuristic, not an official CDC grading.
- Not medical advice; suspected symptoms: seek care, hotline 1922; heat
  injury signs: call 119.
- Keys come from env vars only; never paste keys into chat or repos.
- Binds 127.0.0.1, no login; write actions need user confirmation.
