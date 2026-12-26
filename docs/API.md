# API — taiwan-dengue-heat

Base: `http://127.0.0.1:8935` (no login, localhost only)

| Method | Path | 說明 / Description |
|---|---|---|
| GET | `/` | 雙語 UI / Bilingual UI |
| GET | `/healthz` | 健康檢查 / Health |
| GET | `/api/dengue` | 快取 10 分鐘的縣市彙總＋鄉鎮＋血清型 / Cached county summary, townships, serotypes |
| POST | `/api/refresh` | 立即向疾管署抓取 / Force CDC fetch |
| GET | `/api/trend` | 全國月／週趨勢 / National monthly & weekly trend |
| GET | `/api/trend?county=高雄市` | 單一縣市趨勢 / Per-county trend |
| GET | `/api/heat` | CWA 高溫特報與熱傷害指數（需 `CWA_API_KEY`）/ CWA heat warning & index |
| GET | `/api/ncdr` | NCDR feed 高溫類篩選（免金鑰）/ NCDR heat-filtered alerts |
| GET | `/api/guidance` | 防治建議與高溫燈號 / Prevention guidance & heat levels |
| GET | `/api/subscriptions` | 訂閱規則 demo 與目前狀態 / Demo rules + state |
| POST | `/api/subscriptions` | 新增規則 `{county, threshold}`（近30日本土門檻）/ Add rule |
| POST | `/api/subscriptions/delete` | 刪除規則 `{id}` / Delete rule |
| GET | `/api/export.csv` | 縣市 CSV / Counties CSV |
| GET | `/api/export.csv?type=trend` | 趨勢 CSV / Trend CSV |
| GET | `/api/export.csv?type=townships` | 鄉鎮 CSV / Townships CSV |

Attention: `none_recorded|watch|elevated|high` (local heuristic, unofficial).
Status: `ok|no_key|upstream_error`. Unknown never means safe.
`CWA_API_KEY` is env-only and never returned.
