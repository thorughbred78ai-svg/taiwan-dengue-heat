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
| GET | `/api/timeseries` | 75 條每日／每週／每月歷線目錄 / Catalog of 75 daily/weekly/monthly series |
| GET | `/api/timeseries?series=national_weekly_local` | 單一歷線＋統計（可加 `limit`）/ One series with statistics (`limit` optional) |
| GET | `/api/timeseries.csv?series=national_weekly_local` | 單一歷線 CSV；省略 `series` 為全部 / Series CSV; omit `series` for all |
| GET | `/api/indicators` | 指標儀表板（病例、動能、完整度、CWA/NCDR）/ Indicator dashboard (cases, momentum, completeness, CWA/NCDR) |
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
Series IDs: `national_{daily|weekly|monthly}_{total|local|imported}` and
`county_{daily|weekly|monthly}_local:<county>`. Daily points stop at the
latest onset in the CDC payload and are never zero-filled after it.
Indicators are local aggregates, not official alerts. Judgement:
`known|cannot_judge`; unknown never means safe.
`CWA_API_KEY` is env-only and never returned.

## 日夜主題／六語／本機 AI（批次 B）/ Theme, six languages, local AI

- Primer+Linear 日間／夜間切換（hh-theme-v1，附加 CSS/JS，不改原操作；地圖圖磚/canvas/狀態色維持原色，深色非全頁）。
- 六語 UI（繁中/English/日本語/한국어/Français/Deutsch，`?lang=ja|ko|fr|de`）：部分翻譯，僅主要文案，未譯處維持繁中/英文並於 UI 標示。
- 本機 AI：摘要/分類/問答/異常偵測/報告草稿，Ollama qwen 優先、信心<0.80或複雜才升級雲端（機密永不升級、無雲端金鑰 cannot_judge、高風險人工確認、負載與 90°C 溫度降載/延後、啟停閘門）。詳見 [docs/AI.md](docs/AI.md)。
- 證據：`GET /api/evidence`，未記錄逐筆來源為 cannot_judge，不代表安全。
- 離線行為見上方離線小節；主題/六語/AI 卡為本機附加資源，AI 推論需本機 Ollama，雲端升級需操作者自備金鑰（mode 600，勿入 repo）。
- 截圖缺口：`docs/screenshot.png` 為改版前畫面（未含日夜切換與 AI 卡），待實機重拍，未偽造新圖。
