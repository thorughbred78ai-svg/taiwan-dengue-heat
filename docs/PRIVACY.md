# Privacy / 隱私說明

Creator: HHHuang. License: MIT.

- 本服務在本機 `127.0.0.1` 運行，無登入、無遙測、無分析追蹤。
  This service runs locally on `127.0.0.1` with no login, telemetry, or analytics.
- 個資最小化：疾管署上游 CSV 含居住村里、最小統計區與中心點座標、性別、
  年齡層等細粒度欄位；本專案解析時直接丟棄這些欄位，不儲存、不記錄、
  不回傳，僅聚合至縣市與鄉鎮。地圖標記為縣市約略中心，非病例位置。
  Personal-data minimisation: village, minimum-statistical-area, coordinate,
  gender and age columns in the upstream CDC CSV are dropped at parse time,
  never stored, logged or served; aggregation is county/township only and
  map markers are approximate county centres, not case locations.
- 金鑰（`CWA_API_KEY`，選配）僅由環境變數讀取，只送往氣象署 CWA 官方
  端點，不儲存、不記錄、不回傳前端、不外傳第三方。
  The optional key is read from an env var only and sent only to the official
  CWA endpoint; never stored, logged, returned, or shared.
- 本機資料僅 `data/subscriptions.json`（訂閱規則 demo），留在使用者機器上
  且被 gitignore。Local data is only demo subscription rules, kept on the
  user's machine and git-ignored.
- 瀏覽器會向 OpenStreetMap／國土測繪中心 NLSC 載入地圖圖磚，及 unpkg 的
  MapLibre GL JS 函式庫；除此之外前端不連外。
  The browser loads map tiles (OpenStreetMap / NLSC) and MapLibre GL JS from unpkg;
  the frontend makes no other external calls.
- Telegram 範例（`telegram/`）未預先連接；使用者以自己的 bot token 啟動，
  token 僅由環境變數讀取。The Telegram example is not pre-connected; the
  token comes from an env var only.

## Personal data protection (hh-pii-v1, hh-spec-v5)
- Collect nothing by default; keep the data inventory in this file current (fields/purpose/source/retention/deletion; unknown retention = `cannot_judge`, never assumed safe). Follow `docs/PERSONAL-DATA-PROTECTION.md`: zero-trust API (authn + object-level authz per request, deny by default, fail closed 503 `cannot_judge` when keys unconfigured, bind 127.0.0.1 default), rate limit + cumulative anomaly detection against low-and-slow scraping, bulk-export caps and kill switch, DLP scan/redact before logs/AI prompts/exports/errors/commits (`scripts/check_pii.py`, values never printed), mask personal data in UI/logs, keys in env files mode 600, confidential/personal/unknown never to cloud AI. One clean scan never proves safe.
- 預設不蒐集個資；資料清冊（欄位／目的／來源／保留／刪除）須保持最新，未知保留期 = `cannot_judge`。依 `docs/PERSONAL-DATA-PROTECTION.md` 執行 API 零信任、限流與累積量異常偵測、出口 DLP 掃描遮蔽；機密／個資／未知永不送雲端 AI；單一掃描乾淨不代表安全。
