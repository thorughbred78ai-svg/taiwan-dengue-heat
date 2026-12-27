# MCP — taiwan-dengue-heat

本專案**未內建 MCP Server**；AI Agent 請用 `SKILL.md` + REST API（見 `docs/API.md`），
或以通用 HTTP-to-MCP wrapper 對應下列工具（範例未隨專案出貨測試）：

| Suggested tool | HTTP |
|---|---|
| `dengue_now` | `GET /api/dengue` |
| `dengue_trend` | `GET /api/trend` |
| `dengue_timeseries` | `GET /api/timeseries?series=<id>` |
| `dengue_indicators` | `GET /api/indicators` |
| `heat_now` | `GET /api/heat` |
| `ncdr_heat_alerts` | `GET /api/ncdr` |
| `prevention_guidance` | `GET /api/guidance` |
| `dengue_refresh` | `POST /api/refresh`（需使用者確認） |

This project has **no built-in MCP server**; use SKILL.md + REST, or wrap the
endpoints above with a generic HTTP-to-MCP wrapper (example not shipped/tested).
