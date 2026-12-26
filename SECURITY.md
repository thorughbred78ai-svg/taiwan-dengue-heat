# Security Policy / 資安政策

Creator: HHHuang. License: MIT.

## Reporting / 通報
Please report vulnerabilities via GitHub Issues or Discussions on this
repository. Do not include API keys, tokens, or personal data in reports.
請透過本 repo 的 GitHub Issues 或 Discussions 通報，勿附上金鑰或個人資料。

## Design / 設計原則
- Binds `127.0.0.1` only, no login: do not expose directly to the internet.
  僅綁定 127.0.0.1、無登入，勿直接公開至網際網路。
- The optional `CWA_API_KEY` is read from an environment variable only,
  never stored in the repo, never logged, never returned to the frontend,
  and sent only to the official CWA endpoint. Upstream requests run through
  `curl` with the URL passed via stdin config, so the key never appears in
  process arguments.
  選配金鑰僅由環境變數讀取，不入 repo、不記錄、不回傳前端，只送官方
  端點；curl 設定經 stdin 傳遞，金鑰不進 argv。
- Personal-data minimisation: the upstream CDC CSV contains village,
  minimum-statistical-area, coordinate, gender and age columns. They are
  dropped at parse time and never stored or served; only county/township
  aggregates leave the process.
  個資最小化：上游疾管署 CSV 之村里、最小統計區、座標、性別、年齡欄位
  於解析時即丟棄，不儲存、不回傳；僅輸出縣市／鄉鎮聚合。
- No telemetry, no analytics, no third-party calls besides CDC, CWA
  (optional), NCDR, and map tiles (OpenStreetMap / NLSC) loaded by the browser.
- Local data (`data/subscriptions.json`) stays on the user's machine and is
  git-ignored.
- Dependencies are minimal (axum, tokio, serde, mimalloc) and monitored by
  Dependabot; secret scanning and push protection are enabled on GitHub.
- Release binaries ship with SHA256 checksums and a cosign signature bundle;
  see `docs/SIGNING.md` and `cosign.pub`.

## Supported versions / 支援版本
Only the latest release receives security fixes. 僅最新版本提供資安修正。
