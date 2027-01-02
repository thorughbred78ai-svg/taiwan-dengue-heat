# Taiwan Dengue & Heat Early Warning — Know the risk before summer

> **Pain point:** Dengue and heat risk data are scattered across agencies. This GIS combines CDC county trends, CWA heat warnings and NCDR alerts — and never calls missing data safe.

[English](#english) | [繁體中文](#zh-tw)

**One-line install:** `git clone https://github.com/thorughbred78ai-svg/taiwan-dengue-heat && cd taiwan-dengue-heat && cargo run --release → http://127.0.0.1:8935`

![screenshot](docs/screenshot.png)

**Ecosystem:** [Taiwan GIS AI](https://github.com/thorughbred78ai-svg/taiwan-gis-ai) · [Gov Data MCP](https://github.com/thorughbred78ai-svg/taiwan-gov-data-mcp) · [Showcase](https://thorughbred78ai-svg.github.io/)

---

<a id="zh-tw"></a>

# 台灣登革熱與熱傷害預警 GIS / Taiwan Dengue & Heat Early-Warning GIS

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-axum-orange.svg)](https://www.rust-lang.org/)
[![Creator](https://img.shields.io/badge/Creator-HHHuang-blue.svg)](https://github.com/thorughbred78ai-svg)

[繁體中文](#繁體中文) | [English](#english)

![screenshot](docs/screenshot.png)

## 繁體中文

登革熱本土疫情在哪裡升溫？高溫警示發布了嗎？本平台彙整疾管署登革熱
確定病例（縣市地圖、鄉鎮聚合、月／週趨勢、血清型、境外移入來源）、
氣象署高溫特報與熱傷害指數（選配金鑰）、NCDR 即時警報篩選與防治
建議，協助社區與戶外工作者及早準備。

### 功能
- 縣市 GIS 地圖（MapLibre GL JS，OpenStreetMap／國土測繪中心 NLSC 底圖切換），
  依近 30 日本土病例關注等級著色、病例數決定標記大小；標記為縣市
  約略中心，**非病例位置**
- 縣市彙總（近 12 月總計／本土／境外移入、近 30／90 日本土、最新發病日）、
  鄉鎮聚合前 20、血清型分布、境外移入感染國家
- 趨勢：全國或單一縣市近 12 個月與近 26 週（依發病日，本土／境外堆疊）
- 時間序列：75 條全國／縣市每日、每週、每月歷線（依發病日），含統計摘要與 CSV；
  每日序列只至資料最新發病日，之後不補零
- 指標儀表板：近 7／30／90 日本土病例、7 日動能、境外占比、縣市關注分布、
  資料完整度／新鮮度，以及 CWA／NCDR 高溫指標（本機彙總，非官方警戒）
- 高溫：氣象署 CWA 高溫特報 `W-C0033-005` 與熱傷害指數 `M-A0085-001`
  （選配 `CWA_API_KEY`）；NCDR 民生示警 feed 篩選高溫／熱傷害類（免金鑰）
- 防治建議：巡倒清刷、防蚊、疑似症狀就醫（1922）、高溫黃／橙／紅燈號
  標準與注意事項、熱傷害警訊（119）
- CSV 匯出（縣市／趨勢／鄉鎮）、訂閱規則 demo（本機門檻比對）、
  Telegram 推播範例（`telegram/`）、AI Agent SKILL/API/MCP 說明

### 資料來源（2026-12-26 實測）
- 疾管署開放資料「登革熱近 12 個月每日確定病例」
  `Dengue_Daily_last12m.csv`：**免金鑰**，實測 HTTP 200（約 62KB、
  332 例，發病日 2025/12/03–2026/12/23，本土 37、境外移入 295）。
  上游含居住村里、最小統計區與座標、性別、年齡層等細粒度欄位；
  本專案解析時直接丟棄，只聚合至縣市與鄉鎮，不儲存、不回傳個案層級資料。
- 氣象署 CWA `W-C0033-005`（高溫特報）與 `M-A0085-001`（熱傷害指數）：
  需自備 `CWA_API_KEY`（無金鑰實測皆 401）。未設定時高溫區塊為
  「無法判讀」，不代表無高溫風險。
- NCDR 民生示警 Atom feed：免金鑰，實測 HTTP 200（存取間隔限制
  3 秒，過快回 429；本專案快取 10 分鐘）。僅篩高溫／熱傷害類項目；
  feed 無此類項目不代表安全。

### 快速開始
```bash
# 選配：氣象署金鑰只放本機環境變數，勿入 repo、勿經聊天
export CWA_API_KEY=your_key_here
cargo run --release              # http://127.0.0.1:8935
```
或下載 Release binary 後以相同環境變數執行。systemd socket activation 範例見 `systemd/`。

### 誠實邊界
- 非官方工具、**非醫療建議**；疑似症狀請就醫（防疫專線 1922），
  熱傷害警訊撥 119，正式資訊以疾管署與氣象署公告為準
- 抓取失敗／無金鑰一律「無法判讀」，**不標示安全**；近 30 日無本土
  病例紀錄只代表資料中無紀錄，不代表無傳播風險
- 縣市關注等級為本機透明啟發式（依近 30 日本土病例數），非疾管署官方分級
- 個案細粒度欄位（村里／最小統計區／座標／性別／年齡）解析時即丟棄；
  地圖標記為縣市約略中心，非病例位置
- 趨勢依發病日彙總，通報與研判有時間差，近期週別可能續增；指標為本機彙總，
  非官方警戒，前 7 日本土病例為 0 時動能百分比無法判讀
- 金鑰不儲存、不記錄、不回傳前端，只送往 CWA 官方端點
- 本機 127.0.0.1 無登入，勿直接公開至網際網路

Creator: HHHuang。相關專案見 [台灣水資源開放系列](https://github.com/thorughbred78ai-svg/taiwan-water-open-series)。

## English

Where is local dengue transmission heating up, and has a heat warning been
issued? This platform aggregates Taiwan CDC dengue confirmed cases (county
map, township aggregation, monthly/weekly trends, serotypes, imported-case
sources), CWA heat warnings and heat-injury index (optional key), NCDR
public alerts, and prevention guidance.

### Features
- County GIS map (MapLibre GL JS, OpenStreetMap / NLSC basemap toggle), coloured by
  a last-30-day local-case attention level, marker size by case count;
  markers are approximate county centres, **never case locations**
- County summary (12-month total / local / imported, local cases in the last
  30/90 days, latest onset), top-20 township aggregation, serotype
  distribution, imported-case source countries
- Trends: national or per-county, last 12 months and last 26 weeks by onset
  date, local/imported stacked
- Time series: 75 national/county daily, weekly and monthly series by onset
  date, with summary statistics and CSV; daily points stop at the latest
  onset in the payload and are never zero-filled after it
- Indicator dashboard: local cases over 7/30/90 days, 7-day momentum,
  imported share, county attention distribution, data completeness/freshness,
  and CWA/NCDR heat indicators (local aggregates, not official alerts)
- Heat: CWA heat warning `W-C0033-005` and heat-injury index `M-A0085-001`
  (optional `CWA_API_KEY`); NCDR public-alert feed filtered to heat
  categories (keyless)
- Guidance: breeding-site removal, bite prevention, seeking care (hotline
  1922), CWA yellow/orange/red heat levels, heat-injury warning signs (119)
- CSV export (counties / trend / townships), subscription-rule demo (local
  threshold check), Telegram push example (`telegram/`), AI Agent
  SKILL/API/MCP docs

### Data sources (probed 2026-12-26)
- Taiwan CDC open data, dengue daily confirmed cases (latest 12 months),
  `Dengue_Daily_last12m.csv`: **keyless**, HTTP 200 when probed (about
  62 KB, 332 cases, onset 2025/12/03-2026/12/23; 37 local, 295 imported).
  The upstream file carries village, minimum-statistical-area, coordinate,
  gender and age columns; this project drops them at parse time and
  aggregates to county/township only. No case-level data is stored or served.
- CWA `W-C0033-005` (heat warning) and `M-A0085-001` (heat-injury index):
  user-supplied `CWA_API_KEY` required (both returned 401 without one).
  Unset means the heat section is unknown, never no heat risk.
- NCDR public-alert Atom feed: keyless, HTTP 200 when probed (3-second
  access interval; faster requests get 429; this project caches 10 minutes).
  Filtered to heat categories; no such entry never means safe.

### Quick start
```bash
# Optional: keep the CWA key in a local env var only, never in a repo or chat
export CWA_API_KEY=your_key_here
cargo run --release              # http://127.0.0.1:8935
```

### Honest limits
- Unofficial tool, **not medical advice**; seek care for suspected symptoms
  (epidemic hotline 1922), call 119 for heat-injury warning signs; official
  CDC and CWA announcements prevail
- A failed fetch or missing key is always "unknown", **never safe**; no local
  cases recorded in the last 30 days means no record in the data, not no
  transmission risk
- County attention is a transparent local heuristic (local cases in the last
  30 days), not an official CDC grading
- Case-level columns (village / statistical area / coordinates / gender /
  age) are dropped at parse time; map markers are approximate county centres
- Trends use onset date; reporting and confirmation lag means recent weeks
  may still rise. Indicators are local aggregates, not official alerts; when
  the previous 7 days had zero local cases, momentum percentage cannot be judged
- The key is never stored, logged, or returned to the frontend; it is sent
  only to the official CWA endpoint
- Binds 127.0.0.1 with no login; do not expose directly to the internet
- Township names are proper nouns shown in zh-TW mode; English mode keeps
  counts and the CSV export

Creator: HHHuang. See also the [Taiwan Water Open Series](https://github.com/thorughbred78ai-svg/taiwan-water-open-series).

## 地圖引擎 / Map engine

- 繁體中文：互動地圖使用 MapLibre GL JS 4.7.1 與 OpenFreeMap 向量圖磚（OpenStreetMap 資料）；NLSC 臺灣通用電子地圖與 WMS 疊圖仍可切換。縮放、拖曳、popup 與搜尋行為維持不變；無資料或無法判讀時不標示安全。
- English: Interactive maps use MapLibre GL JS 4.7.1 with OpenFreeMap vector tiles (OpenStreetMap data); NLSC e-Map raster and WMS overlays remain switchable. Zoom, pan, popups and search are preserved; missing or cannot-judge data is never shown as safe.

## Bind address / 綁定位址

By default the server binds `127.0.0.1` on its default port. Set `PORT` to change the port, or `BIND_ADDR=host:port` to override the full bind address (e.g. `BIND_ADDR=127.0.0.1:9000`). If the address is already in use, the program prints an error and exits non-zero. Binding a non-loopback address exposes the service to your network — do so only intentionally.

預設綁定 `127.0.0.1` 與預設埠。可用 `PORT` 改埠，或以 `BIND_ADDR=host:port` 覆寫完整綁定位址（例如 `BIND_ADDR=127.0.0.1:9000`）。位址已被占用時，程式會印出錯誤並以非零狀態退出。綁定非 loopback 位址會將服務暴露於網路，請僅在有意為之時使用。

---

## Offline behaviour / 離線行為

- 繁體中文：本機服務可離線啟動，但前端 CDN 資源與地圖圖磚需連網，離線時地圖可能空白、部分前端功能不可用；上游即時資料亦需連線至官方來源，斷網或來源失敗時資料無法更新、可能缺漏或過期，不得視為即時狀態或安全結論（無法判讀不等於安全）。本套未提供 service worker 離線快取。
- English: The local service starts offline, but CDN assets and map tiles need connectivity, so offline the map may be blank and some front-end features unavailable; upstream realtime data also requires reaching the official sources, and when the network or a source fails the data cannot update and may be missing or stale — never treat it as live state or a safety conclusion (cannot-judge is not safe). No service-worker offline cache is provided.

## 日夜主題／六語／本機 AI（批次 B）/ Theme, six languages, local AI

- Primer+Linear 日間／夜間切換（hh-theme-v1，附加 CSS/JS，不改原操作；地圖圖磚/canvas/狀態色維持原色，深色非全頁）。
- 六語 UI（繁中/English/日本語/한국어/Français/Deutsch，`?lang=ja|ko|fr|de`）：部分翻譯，僅主要文案，未譯處維持繁中/英文並於 UI 標示。
- 本機 AI：摘要/分類/問答/異常偵測/報告草稿，Ollama qwen 優先、信心<0.80或複雜才升級雲端（機密永不升級、無雲端金鑰 cannot_judge、高風險人工確認、負載與 90°C 溫度降載/延後、啟停閘門）。詳見 [docs/AI.md](docs/AI.md)。
- 證據：`GET /api/evidence`，未記錄逐筆來源為 cannot_judge，不代表安全。
- 離線行為見上方離線小節；主題/六語/AI 卡為本機附加資源，AI 推論需本機 Ollama，雲端升級需操作者自備金鑰（mode 600，勿入 repo）。
- 截圖缺口：`docs/screenshot.png` 為改版前畫面（未含日夜切換與 AI 卡），待實機重拍，未偽造新圖。
