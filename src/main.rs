// 台灣登革熱與熱傷害預警 GIS / Taiwan Dengue & Heat Early-Warning GIS
// Creator: HHHuang. License: MIT.
//
// 功能：登革熱確定病例縣市地圖與趨勢、鄉鎮聚合、血清型與境外移入來源、
//       氣象署高溫特報／熱傷害指數（選配金鑰）、NCDR 即時警報篩選、
//       防治建議、訂閱規則 demo、CSV 匯出。
//
// 資料來源（2026-12-26 實測）：
//   衛生福利部疾病管制署開放資料「登革熱近12個月每日確定病例」
//     GET https://od.cdc.gov.tw/eic/Dengue_Daily_last12m.csv
//     免金鑰實測 HTTP 200（約 62KB、332 列，發病日 2025/12/03–2026/12/23）。
//     上游每列含居住村里、最小統計區與中心點座標、性別、年齡層等細粒度
//     欄位；本專案解析時直接丟棄這些欄位，只保留發病日、居住縣市／鄉鎮、
//     是否境外移入、感染國家、血清型、確定病例數並聚合呈現，不儲存、
//     不回傳任何個案層級資料。地圖標記為縣市約略中心，非病例位置。
//     （1998 年起全量檔 Dengue_Daily.csv 約 18MB，本專案不抓取。）
//   氣象署 CWA W-C0033-005（天氣特報－高溫）與 M-A0085-001（熱傷害指數
//     及警示）：無 Authorization 實測皆 HTTP 401，需使用者自備
//     CWA_API_KEY（選配）；未設定時誠實標示無法判讀，不代表無高溫風險。
//   國家災害防救科技中心 NCDR 民生示警 Atom feed
//     GET https://alerts.ncdr.nat.gov.tw/RssAtomFeed.ashx
//     免金鑰實測 HTTP 200（存取間隔限制 3 秒，過快回 429；本專案快取
//     10 分鐘）。僅篩選高溫／熱傷害類項目；feed 無此類項目不代表安全。
// 金鑰：只讀環境變數 CWA_API_KEY（建議放
//       ~/.config/taiwan-open/dengue-heat.env mode 600 以 systemd
//       EnvironmentFile 載入），不寫入 repo、不記錄、不回傳前端、
//       只送往 CWA 官方端點（curl 設定經 stdin，金鑰不進 argv）。
// 誠實邊界：抓取失敗／無金鑰一律「無法判讀」，絕不標示安全；近 30 日無
//       本土病例紀錄只代表資料中無紀錄，不代表無傳播風險。縣市關注等級
//       為本機透明啟發式（依近 30 日本土病例數），非疾管署官方分級。
//       非官方工具、非醫療建議；疑似症狀請就醫，防疫專線 1922，
//       正式資訊以疾管署與氣象署公告為準。
// 上游抓取以系統 curl 子程序進行（與同系列專案一致）；快取 10 分鐘。

#[cfg(feature = "mimalloc")]
service_core::define_global_allocator!();

use axum::{
    extract::{Query, State},
    http::{header, StatusCode},
    response::{Html, IntoResponse, Json, Response},
    routing::{get, post},
    Router,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

mod ai_feature;
mod ai_status;
const INDEX: &str = include_str!("index.html");
const CDC_DENGUE_URL: &str = "https://od.cdc.gov.tw/eic/Dengue_Daily_last12m.csv";
const CWA_HEAT_WARN_URL: &str = "https://opendata.cwa.gov.tw/api/v1/rest/datastore/W-C0033-005";
const CWA_HEAT_INDEX_URL: &str = "https://opendata.cwa.gov.tw/api/v1/rest/datastore/M-A0085-001";
const NCDR_FEED_URL: &str = "https://alerts.ncdr.nat.gov.tw/RssAtomFeed.ashx";
const APP_UA: &str = "taiwan-dengue-heat/1.0 (open source; contact via GitHub)";
const CACHE_TTL_SECS: u64 = 600;

fn now_epoch() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Days since civil epoch (Howard Hinnant's algorithm).
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    tw_data_utils::days_from_civil(y, m, d)
}

/// Parse "2026/12/23" (or with '-') into days since epoch.
fn parse_date_days(s: &str) -> Option<i64> {
    let parts: Vec<&str> = s.trim().split(|c| c == '/' || c == '-').collect();
    if parts.len() != 3 {
        return None;
    }
    let y: i64 = parts[0].trim().parse().ok()?;
    let m: u32 = parts[1].trim().parse().ok()?;
    let d: u32 = parts[2].trim().parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    Some(days_from_civil(y, m, d))
}

/// Today in Asia/Taipei (UTC+8, no DST) as days since epoch.
fn today_taipei_days() -> i64 {
    (now_epoch() + 8 * 3600).div_euclid(86400)
}

fn days_to_ymd(days: i64) -> (i64, u32, u32) {
    // Inverse of days_from_civil.
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn fmt_days(days: i64) -> String {
    let (y, m, d) = days_to_ymd(days);
    format!("{y:04}/{m:02}/{d:02}")
}

// ------------------------------------------------------------------ counties
/// (zh as used by CDC, en, approx centre lat, lon). Centres are approximate
/// county seats for map markers only — never case locations.
const COUNTIES: &[(&str, &str, f64, f64)] = &[
    ("台北市", "Taipei", 25.0375, 121.5637),
    ("新北市", "New Taipei", 25.0120, 121.4650),
    ("桃園市", "Taoyuan", 24.9930, 121.3010),
    ("台中市", "Taichung", 24.1370, 120.6860),
    ("台南市", "Tainan", 23.0000, 120.2270),
    ("高雄市", "Kaohsiung", 22.6270, 120.3010),
    ("基隆市", "Keelung", 25.1280, 121.7420),
    ("新竹市", "Hsinchu City", 24.8040, 120.9680),
    ("新竹縣", "Hsinchu County", 24.8390, 121.0120),
    ("苗栗縣", "Miaoli", 24.5600, 120.8200),
    ("彰化縣", "Changhua", 24.0800, 120.5400),
    ("南投縣", "Nantou", 23.9100, 120.9900),
    ("雲林縣", "Yunlin", 23.7100, 120.5400),
    ("嘉義市", "Chiayi City", 23.4800, 120.4500),
    ("嘉義縣", "Chiayi County", 23.4500, 120.3300),
    ("屏東縣", "Pingtung", 22.5500, 120.6200),
    ("宜蘭縣", "Yilan", 24.7000, 121.7400),
    ("花蓮縣", "Hualien", 23.9900, 121.6000),
    ("台東縣", "Taitung", 22.7600, 121.1500),
    ("澎湖縣", "Penghu", 23.5700, 119.5800),
    ("金門縣", "Kinmen", 24.4300, 118.3200),
    ("連江縣", "Lienchiang", 26.1500, 119.9500),
];

fn normalize_county(s: &str) -> String {
    s.trim().replace('臺', "台")
}

fn county_en(zh: &str) -> String {
    let n = normalize_county(zh);
    COUNTIES.iter().find(|c| c.0 == n).map(|c| c.1.to_string()).unwrap_or_else(|| "Other".into())
}

/// Local heuristic attention level from local cases in the last 30 days.
/// Transparent and unofficial; zero is "no record", never "safe".
fn attention_level(local_30d: i64) -> &'static str {
    match local_30d {
        i64::MIN..=0 => "none_recorded",
        1..=2 => "watch",
        3..=9 => "elevated",
        _ => "high",
    }
}

fn attention_color(level: &str) -> &'static str {
    match level {
        "watch" => "#f7d117",
        "elevated" => "#f7941d",
        "high" => "#ed1c24",
        _ => "#64748b",
    }
}

// ------------------------------------------------------------------- models
/// One aggregated input row after personal fields are dropped at parse time.
#[derive(Clone, Debug)]
struct CaseRow {
    onset_days: Option<i64>,
    county: String,
    township: String,
    imported: bool,
    source_country: String,
    serotype: String,
    cases: i64,
}

#[derive(Clone, Serialize, Default)]
struct CountySummary {
    county: String,
    county_en: String,
    lat: Option<f64>,
    lon: Option<f64>,
    total: i64,
    local: i64,
    imported: i64,
    local_30d: i64,
    local_90d: i64,
    total_30d: i64,
    attention: String,
    color: String,
    latest_onset: Option<String>,
}

#[derive(Clone, Serialize, Default)]
struct TownshipSummary {
    county: String,
    county_en: String,
    township: String,
    total: i64,
    local: i64,
    imported: i64,
}

#[derive(Clone, Serialize, Deserialize)]
struct Rule {
    id: String,
    county: String,
    threshold: i64,
    created_at: i64,
}

#[derive(Clone, Default)]
struct DengueData {
    status: String, // ok | upstream_error
    error: Option<String>,
    fetched_at: Option<i64>,
    rows: Vec<CaseRow>,
}

struct AppState {
    dengue_cache: Mutex<Option<(Instant, DengueData)>>,
    heat_cache: Mutex<Option<(Instant, Value)>>,
    ncdr_cache: Mutex<Option<(Instant, Value)>>,
    rules: Mutex<Vec<Rule>>,
    last_activity: Mutex<Instant>,
}

fn data_dir() -> std::path::PathBuf {
    std::env::var("DENGUE_HEAT_DATA_DIR").map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::path::PathBuf::from("data"))
}

fn load_json<T: for<'de> Deserialize<'de> + Default>(name: &str) -> T {
    let p = data_dir().join(name);
    std::fs::read_to_string(p).ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_json<T: Serialize>(name: &str, v: &T) {
    let dir = data_dir();
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(s) = serde_json::to_string(v) {
        let tmp = dir.join(format!("{name}.tmp"));
        if std::fs::write(&tmp, s).is_ok() {
            let _ = std::fs::rename(&tmp, dir.join(name));
        }
    }
}

fn csv_escape(s: &str) -> String {
    tw_data_utils::csv_escape(s)
}

fn url_encode(s: &str) -> String {
    tw_data_utils::url_encode(s)
}

fn curl_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Fetch via curl; URL (which may carry the API key) goes through stdin config
/// so the key never appears in argv or logs.
async fn curl_fetch(url: &str, timeout_secs: u64) -> Result<(u16, Vec<u8>), String> {
    let mut cfg = String::new();
    cfg.push_str("silent\nshow-error\ncompressed\n");
    cfg.push_str(&format!("max-time = {timeout_secs}\n"));
    cfg.push_str(&format!("user-agent = \"{}\"\n", curl_escape(APP_UA)));
    cfg.push_str("write-out = \"\\n%{http_code}\"\n");
    cfg.push_str(&format!("url = \"{}\"\n", curl_escape(url)));
    let mut child = tokio::process::Command::new("curl")
        .args(["-K", "-"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("curl spawn failed: {e}"))?;
    use tokio::io::AsyncWriteExt;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(cfg.as_bytes()).await;
    }
    let out = child.wait_with_output().await.map_err(|e| format!("curl wait failed: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let (body, code) = match text.rfind('\n') {
        Some(i) => (text[..i].to_string(), text[i + 1..].trim().parse::<u16>().unwrap_or(0)),
        None => (text, 0),
    };
    if code == 0 {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() { "upstream empty response".into() } else { err });
    }
    Ok((code, body.into_bytes()))
}

// ------------------------------------------------------------------ parsing
/// Split one CSV line, honouring double-quoted fields.
fn split_csv_line(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if in_quotes && chars.peek() == Some(&'"') => {
                cur.push('"');
                chars.next();
            }
            '"' => in_quotes = !in_quotes,
            ',' if !in_quotes => {
                out.push(cur.trim().to_string());
                cur = String::new();
            }
            _ => cur.push(c),
        }
    }
    out.push(cur.trim().to_string());
    out
}

/// Parse the CDC dengue CSV. Only aggregate-safe columns are read; village,
/// minimum-statistical-area, coordinates, gender and age columns present in
/// the upstream file are never touched.
fn parse_dengue_csv(text: &str) -> Vec<CaseRow> {
    let text = text.trim_start_matches('\u{feff}');
    let mut lines = text.lines();
    let header = match lines.next() {
        Some(h) => split_csv_line(h),
        None => return Vec::new(),
    };
    let col = |name: &str| header.iter().position(|h| h == name);
    let (Some(i_onset), Some(i_county), Some(i_imported)) =
        (col("發病日"), col("居住縣市"), col("是否境外移入"))
    else {
        return Vec::new();
    };
    let i_town = col("居住鄉鎮");
    let i_country = col("感染國家");
    let i_serotype = col("血清型");
    let i_cases = col("確定病例數");
    let get = |f: &[String], i: Option<usize>| -> String {
        i.and_then(|idx| f.get(idx)).cloned().unwrap_or_default()
    };
    let mut rows = Vec::new();
    for line in lines {
        if line.trim().is_empty() {
            continue;
        }
        let f = split_csv_line(line);
        let county = normalize_county(&get(&f, Some(i_county)));
        if county.is_empty() {
            continue;
        }
        let cases: i64 = get(&f, i_cases).parse().unwrap_or(1);
        rows.push(CaseRow {
            onset_days: parse_date_days(&get(&f, Some(i_onset))),
            county,
            township: get(&f, i_town),
            imported: get(&f, Some(i_imported)) == "是",
            source_country: get(&f, i_country),
            serotype: get(&f, i_serotype),
            cases: if cases > 0 { cases } else { 1 },
        });
    }
    rows
}

fn summarize_counties(rows: &[CaseRow], today: i64) -> Vec<CountySummary> {
    let mut map: HashMap<String, CountySummary> = HashMap::new();
    for (zh, en, lat, lon) in COUNTIES {
        map.insert(zh.to_string(), CountySummary {
            county: zh.to_string(),
            county_en: en.to_string(),
            lat: Some(*lat),
            lon: Some(*lon),
            attention: "none_recorded".into(),
            color: attention_color("none_recorded").into(),
            ..Default::default()
        });
    }
    for r in rows {
        let e = map.entry(r.county.clone()).or_insert_with(|| CountySummary {
            county: r.county.clone(),
            county_en: county_en(&r.county),
            attention: "none_recorded".into(),
            color: attention_color("none_recorded").into(),
            ..Default::default()
        });
        e.total += r.cases;
        if r.imported {
            e.imported += r.cases;
        } else {
            e.local += r.cases;
        }
        if let Some(d) = r.onset_days {
            if today - d < 30 && d <= today {
                e.total_30d += r.cases;
                if !r.imported {
                    e.local_30d += r.cases;
                }
            }
            if today - d < 90 && d <= today && !r.imported {
                e.local_90d += r.cases;
            }
            let ds = fmt_days(d);
            if e.latest_onset.as_deref().map(|x| ds.as_str() > x).unwrap_or(true) {
                e.latest_onset = Some(ds);
            }
        }
    }
    let mut out: Vec<CountySummary> = map.into_values().collect();
    for c in &mut out {
        c.attention = attention_level(c.local_30d).to_string();
        c.color = attention_color(&c.attention).to_string();
    }
    out.sort_by(|a, b| {
        b.local_30d.cmp(&a.local_30d)
            .then(b.local.cmp(&a.local))
            .then(b.total.cmp(&a.total))
            .then(a.county.cmp(&b.county))
    });
    out
}

fn summarize_townships(rows: &[CaseRow], limit: usize) -> Vec<TownshipSummary> {
    let mut map: HashMap<(String, String), TownshipSummary> = HashMap::new();
    for r in rows {
        if r.township.is_empty() {
            continue;
        }
        let e = map.entry((r.county.clone(), r.township.clone()))
            .or_insert_with(|| TownshipSummary {
                county: r.county.clone(),
                county_en: county_en(&r.county),
                township: r.township.clone(),
                ..Default::default()
            });
        e.total += r.cases;
        if r.imported {
            e.imported += r.cases;
        } else {
            e.local += r.cases;
        }
    }
    let mut out: Vec<TownshipSummary> = map.into_values().collect();
    out.sort_by(|a, b| b.local.cmp(&a.local).then(b.total.cmp(&a.total)));
    out.truncate(limit);
    out
}

/// Monthly local/imported series for the last 12 months (by onset date).
fn monthly_trend(rows: &[CaseRow], county: Option<&str>, today: i64) -> Vec<Value> {
    let (ty, tm, _) = days_to_ymd(today);
    let mut months: Vec<(i64, u32)> = Vec::new();
    for back in (0..12).rev() {
        let idx = ty * 12 + (tm as i64 - 1) - back;
        months.push((idx.div_euclid(12), (idx.rem_euclid(12) + 1) as u32));
    }
    months.iter().map(|(y, m)| {
        let (mut local, mut imported) = (0i64, 0i64);
        for r in rows {
            if let Some(c) = county {
                if r.county != c {
                    continue;
                }
            }
            if let Some(d) = r.onset_days {
                let (ry, rm, _) = days_to_ymd(d);
                if ry == *y && rm == *m {
                    if r.imported { imported += r.cases; } else { local += r.cases; }
                }
            }
        }
        json!({ "month": format!("{y:04}-{m:02}"), "local": local, "imported": imported,
                "total": local + imported })
    }).collect()
}

/// Weekly local/imported series: 26 consecutive 7-day buckets ending today.
fn weekly_trend(rows: &[CaseRow], county: Option<&str>, today: i64) -> Vec<Value> {
    (0..26).rev().map(|back| {
        let end = today - back * 7;
        let start = end - 6;
        let (mut local, mut imported) = (0i64, 0i64);
        for r in rows {
            if let Some(c) = county {
                if r.county != c {
                    continue;
                }
            }
            if let Some(d) = r.onset_days {
                if d >= start && d <= end {
                    if r.imported { imported += r.cases; } else { local += r.cases; }
                }
            }
        }
        json!({ "week_start": fmt_days(start), "week_end": fmt_days(end),
                "local": local, "imported": imported, "total": local + imported })
    }).collect()
}

fn top_counts<'a>(items: impl Iterator<Item = (&'a str, i64)>, limit: usize) -> Vec<Value> {
    let mut map: HashMap<String, i64> = HashMap::new();
    for (k, n) in items {
        if !k.is_empty() {
            *map.entry(k.to_string()).or_default() += n;
        }
    }
    let mut v: Vec<(String, i64)> = map.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v.truncate(limit);
    v.into_iter().map(|(name, count)| json!({ "name": name, "count": count })).collect()
}

fn rule_state(rule: &Rule, counties: &[CountySummary], data_ok: bool) -> &'static str {
    if !data_ok {
        return "unknown";
    }
    match counties.iter().find(|c| c.county == rule.county) {
        None => "unknown",
        Some(c) => {
            if c.local_30d >= rule.threshold { "triggered" } else { "not_triggered" }
        }
    }
}

// ------------------------------------------------------------------- fetch
async fn fetch_dengue() -> DengueData {
    match curl_fetch(CDC_DENGUE_URL, 30).await {
        Ok((status, body)) if (200..300).contains(&status) => {
            let text = String::from_utf8_lossy(&body);
            let rows = parse_dengue_csv(&text);
            if rows.is_empty() {
                DengueData {
                    status: "upstream_error".into(),
                    error: Some("empty_or_unexpected_payload".into()),
                    fetched_at: Some(now_epoch()),
                    rows,
                }
            } else {
                DengueData {
                    status: "ok".into(),
                    error: None,
                    fetched_at: Some(now_epoch()),
                    rows,
                }
            }
        }
        Ok((status, _)) => DengueData {
            status: "upstream_error".into(),
            error: Some(format!("http_{status}")),
            fetched_at: Some(now_epoch()),
            rows: Vec::new(),
        },
        Err(e) => DengueData {
            status: "upstream_error".into(),
            error: Some(e.chars().take(200).collect()),
            fetched_at: Some(now_epoch()),
            rows: Vec::new(),
        },
    }
}

async fn get_dengue(state: &Arc<AppState>, force: bool) -> DengueData {
    if !force {
        let c = state.dengue_cache.lock().unwrap();
        if let Some((t, d)) = &*c {
            if t.elapsed() < Duration::from_secs(CACHE_TTL_SECS) {
                return d.clone();
            }
        }
    }
    let data = fetch_dengue().await;
    *state.dengue_cache.lock().unwrap() = Some((Instant::now(), data.clone()));
    data
}

fn dengue_json(data: &DengueData) -> Value {
    let today = today_taipei_days();
    let rows = &data.rows;
    let total: i64 = rows.iter().map(|r| r.cases).sum();
    let local: i64 = rows.iter().filter(|r| !r.imported).map(|r| r.cases).sum();
    let imported: i64 = total - local;
    let in_window = |days: i64, local_only: bool| -> i64 {
        rows.iter()
            .filter(|r| (!local_only || !r.imported)
                && r.onset_days.map(|d| today - d < days && d <= today).unwrap_or(false))
            .map(|r| r.cases)
            .sum()
    };
    let onset_days: Vec<i64> = rows.iter().filter_map(|r| r.onset_days).collect();
    json!({
        "status": data.status,
        "judgement": if data.status == "ok" { "known" } else { "unknown" },
        "error": data.error,
        "fetched_at": data.fetched_at,
        "today_taipei": fmt_days(today),
        "window_note_zh": "近30/90日以今日（台北時間）往前計算、依發病日；資料通報有時間差，最新發病日見 latest_onset",
        "window_note_en": "Last-30/90-day windows count back from today (Taipei) by onset date; reporting lag applies, see latest_onset",
        "total_cases": total,
        "local_cases": local,
        "imported_cases": imported,
        "local_30d": in_window(30, true),
        "local_90d": in_window(90, true),
        "total_30d": in_window(30, false),
        "earliest_onset": onset_days.iter().min().map(|d| fmt_days(*d)),
        "latest_onset": onset_days.iter().max().map(|d| fmt_days(*d)),
        "counties": summarize_counties(rows, today),
        "townships_top": summarize_townships(rows, 20),
        "serotypes": top_counts(rows.iter().map(|r| (r.serotype.as_str(), r.cases)), 10),
        "serotype_unspecified": rows.iter().filter(|r| r.serotype.is_empty()).map(|r| r.cases).sum::<i64>(),
        "imported_countries": top_counts(
            rows.iter().filter(|r| r.imported).map(|r| (r.source_country.as_str(), r.cases)), 15),
        "attention_note_zh": "縣市關注等級為本機啟發式（依近30日本土病例數：0 無紀錄、1-2 留意、3-9 升高、10+ 高），非疾管署官方分級；無紀錄不代表無風險或安全",
        "attention_note_en": "County attention is a local heuristic (local cases in last 30 days: 0 none recorded, 1-2 watch, 3-9 elevated, 10+ high), not an official CDC grading; none recorded never means no risk or safe",
        "source_zh": "疾管署開放資料「登革熱近12個月每日確定病例」Dengue_Daily_last12m.csv（免金鑰，2026-12-26 實測 200）；村里/最小統計區/座標/性別/年齡欄位解析時即丟棄，僅聚合至縣市與鄉鎮，地圖為縣市約略中心非病例位置",
        "source_en": "Taiwan CDC open data, dengue daily confirmed cases (latest 12 months), Dengue_Daily_last12m.csv (keyless, probed 2026-12-26, HTTP 200); village, statistical-area, coordinate, gender and age columns are dropped at parse time; aggregation is county/township only and map markers are approximate county centres, not case locations",
        "disclaimer_zh": "非官方工具、非醫療建議；抓取失敗為無法判讀，不代表無疫情或安全。疑似登革熱症狀（發燒、頭痛、後眼窩痛、肌肉關節痛、出疹）請儘速就醫並告知旅遊活動史，防疫專線 1922，正式資訊以疾管署公告為準",
        "disclaimer_en": "Unofficial tool, not medical advice; a failed fetch means unknown, never no outbreak or safe. With suspected dengue symptoms (fever, headache, pain behind the eyes, muscle/joint pain, rash) seek care promptly and mention travel/activity history; epidemic hotline 1922; official CDC announcements prevail",
        "official_site": "https://www.cdc.gov.tw",
    })
}

// -------------------------------------------------------------------- heat
/// Recursively collect heat-warning-like objects from a CWA payload:
/// objects carrying a location name plus phenomena/significance/headline.
fn collect_heat_alerts(v: &Value, out: &mut Vec<Value>) {
    collect_heat_alerts_inner(v, "", out);
}

fn collect_heat_alerts_inner(v: &Value, inherited_location: &str, out: &mut Vec<Value>) {
    match v {
        Value::Object(map) => {
            let get_s = |k: &str| map.get(k).and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
            let own_location = ["locationName", "LocationName", "location", "areaDesc"]
                .iter().map(|k| get_s(k)).find(|s| !s.is_empty()).unwrap_or_default();
            let location = if own_location.is_empty() {
                inherited_location.to_string()
            } else {
                own_location
            };
            let phenomena = ["phenomena", "Phenomena", "headline", "Headline", "event"]
                .iter().map(|k| get_s(k)).find(|s| !s.is_empty()).unwrap_or_default();
            let significance = ["significance", "Significance", "severity"]
                .iter().map(|k| get_s(k)).find(|s| !s.is_empty()).unwrap_or_default();
            if !location.is_empty() && (!phenomena.is_empty() || !significance.is_empty()) {
                out.push(json!({
                    "location": location,
                    "phenomena": phenomena,
                    "significance": significance,
                }));
            }
            for val in map.values() {
                collect_heat_alerts_inner(val, &location, out);
            }
        }
        Value::Array(a) => a.iter().for_each(|x| collect_heat_alerts_inner(x, inherited_location, out)),
        _ => {}
    }
}

/// Recursively collect numeric values whose key mentions heat index.
fn collect_heat_index(v: &Value, out: &mut Vec<f64>) {
    match v {
        Value::Object(map) => {
            for (k, val) in map {
                let lk = k.to_lowercase();
                if lk.contains("heat") && (lk.contains("index") || lk.contains("injury")) {
                    if let Some(x) = val.as_f64()
                        .or_else(|| val.as_str().and_then(|s| s.trim().parse::<f64>().ok()))
                    {
                        if x >= 0.0 {
                            out.push(x);
                        }
                    }
                } else {
                    collect_heat_index(val, out);
                }
            }
        }
        Value::Array(a) => a.iter().for_each(|x| collect_heat_index(x, out)),
        _ => {}
    }
}

async fn fetch_heat() -> Value {
    let key = std::env::var("CWA_API_KEY").unwrap_or_default();
    if key.trim().is_empty() {
        return json!({
            "status": "no_key", "judgement": "unknown", "has_key": false,
            "heat_alerts": [], "max_heat_index": null,
            "note_zh": "氣象署 CWA 高溫特報 W-C0033-005 與熱傷害指數 M-A0085-001 需使用者自備 CWA_API_KEY（無金鑰實測 401）；未設定時無法判讀，不代表無高溫風險。NCDR 警報篩選見 /api/ncdr",
            "note_en": "CWA heat warning W-C0033-005 and heat-injury index M-A0085-001 need a user-supplied CWA_API_KEY (401 without one, probed); unset means unknown, never no heat risk. See /api/ncdr for NCDR alert filtering",
        });
    }
    let warn_url = format!("{}?Authorization={}&format=JSON",
        CWA_HEAT_WARN_URL, url_encode(key.trim()));
    let (status, alerts, warn_err) = match curl_fetch(&warn_url, 30).await {
        Ok((code, body)) if (200..300).contains(&code) => {
            match serde_json::from_slice::<Value>(&body) {
                Ok(v) => {
                    let mut found = Vec::new();
                    collect_heat_alerts(&v, &mut found);
                    found.dedup();
                    ("ok", found, None)
                }
                Err(_) => ("upstream_error", Vec::new(), Some("non_json_response".to_string())),
            }
        }
        Ok((code, _)) => ("upstream_error", Vec::new(), Some(format!("http_{code}"))),
        Err(e) => ("upstream_error", Vec::new(), Some(e.chars().take(200).collect())),
    };
    let idx_url = format!("{}?Authorization={}&format=JSON",
        CWA_HEAT_INDEX_URL, url_encode(key.trim()));
    let max_heat_index = match curl_fetch(&idx_url, 30).await {
        Ok((code, body)) if (200..300).contains(&code) => {
            serde_json::from_slice::<Value>(&body).ok().and_then(|v| {
                let mut vals = Vec::new();
                collect_heat_index(&v, &mut vals);
                if vals.is_empty() { None } else { Some(vals.iter().cloned().fold(f64::MIN, f64::max)) }
            })
        }
        _ => None,
    };
    // An empty parse is not proof that no warning is in force.
    let judgement = if status == "ok" && !alerts.is_empty() { "known" } else { "unknown" };
    json!({
        "status": status, "judgement": judgement, "has_key": true,
        "error": warn_err,
        "heat_alerts": alerts,
        "max_heat_index": max_heat_index,
        "note_zh": "氣象署 CWA W-C0033-005 高溫特報與 M-A0085-001 熱傷害指數（本機解析）；回應中未解析到特報項目時無法判讀，不代表無高溫風險，正式資訊以氣象署高溫資訊為準",
        "note_en": "CWA W-C0033-005 heat warnings and M-A0085-001 heat-injury index (locally parsed); no parsed warning item means unknown, never no heat risk; official CWA heat information prevails",
    })
}

async fn get_heat(state: &Arc<AppState>) -> Value {
    {
        let c = state.heat_cache.lock().unwrap();
        if let Some((t, v)) = &*c {
            if t.elapsed() < Duration::from_secs(CACHE_TTL_SECS) {
                return v.clone();
            }
        }
    }
    let v = fetch_heat().await;
    *state.heat_cache.lock().unwrap() = Some((Instant::now(), v.clone()));
    v
}

async fn api_heat(State(state): State<Arc<AppState>>) -> Json<Value> {
    Json(get_heat(&state).await)
}

// -------------------------------------------------------------------- NCDR
fn xml_tag(block: &str, tag: &str) -> String {
    let open = format!("<{tag}");
    if let Some(i) = block.find(&open) {
        if let Some(j) = block[i..].find('>') {
            let rest = &block[i + j + 1..];
            let close = format!("</{tag}>");
            if let Some(k) = rest.find(&close) {
                return rest[..k].trim().to_string();
            }
        }
    }
    String::new()
}

fn xml_attr(block: &str, tag: &str, attr: &str) -> String {
    let open = format!("<{tag}");
    if let Some(i) = block.find(&open) {
        if let Some(j) = block[i..].find('>') {
            let head = &block[i..i + j];
            let needle = format!("{attr}=\"");
            if let Some(k) = head.find(&needle) {
                let rest = &head[k + needle.len()..];
                if let Some(e) = rest.find('"') {
                    return rest[..e].to_string();
                }
            }
        }
    }
    String::new()
}

/// Parse the NCDR Atom feed; keep only heat-related entries, count the rest.
fn parse_ncdr_feed(xml: &str) -> (usize, Vec<Value>, Vec<Value>) {
    let mut total = 0usize;
    let mut heat = Vec::new();
    let mut categories: HashMap<String, i64> = HashMap::new();
    for entry in xml.split("<entry>").skip(1) {
        let block = entry.split("</entry>").next().unwrap_or("");
        total += 1;
        let title = xml_tag(block, "title");
        let category = xml_attr(block, "category", "term");
        if !category.is_empty() {
            *categories.entry(category.clone()).or_default() += 1;
        }
        let is_heat = ["高溫", "熱傷害", "熱浪"].iter()
            .any(|k| title.contains(k) || category.contains(k));
        if is_heat {
            heat.push(json!({
                "title": title,
                "category": category,
                "author": xml_tag(block, "name"),
                "updated": xml_tag(block, "updated"),
                "summary": xml_tag(block, "summary"),
                "link": xml_attr(block, "link", "href"),
            }));
        }
    }
    let mut cats: Vec<Value> = categories.into_iter()
        .map(|(name, count)| json!({ "name": name, "count": count })).collect();
    cats.sort_by(|a, b| b["count"].as_i64().cmp(&a["count"].as_i64()));
    (total, heat, cats)
}

async fn fetch_ncdr() -> Value {
    match curl_fetch(NCDR_FEED_URL, 30).await {
        Ok((code, body)) if (200..300).contains(&code) => {
            let text = String::from_utf8_lossy(&body).to_string();
            let (total, heat, cats) = parse_ncdr_feed(&text);
            if total == 0 {
                return json!({
                    "status": "upstream_error", "judgement": "unknown",
                    "error": "empty_or_unexpected_feed",
                    "feed_entries": 0, "heat_alerts": [], "categories": [],
                    "note_zh": "NCDR feed 解析不到項目，無法判讀，不代表無警報或安全",
                    "note_en": "No entries parsed from the NCDR feed; unknown, never no alerts or safe",
                });
            }
            json!({
                "status": "ok",
                // Absence of a heat entry in the feed is not proof of safety.
                "judgement": if heat.is_empty() { "unknown" } else { "known" },
                "fetched_at": now_epoch(),
                "feed_entries": total,
                "heat_alerts": heat,
                "categories": cats,
                "note_zh": "NCDR 民生示警 Atom feed（免金鑰，快取10分鐘尊重其3秒存取間隔限制）僅篩高溫/熱傷害類；目前無此類項目不代表無高溫風險或安全",
                "note_en": "NCDR public-alert Atom feed (keyless, cached 10 minutes respecting its 3-second access interval), filtered to heat categories; no such entry right now never means no heat risk or safe",
            })
        }
        Ok((code, _)) => json!({
            "status": "upstream_error", "judgement": "unknown",
            "error": format!("http_{code}"),
            "feed_entries": 0, "heat_alerts": [], "categories": [],
            "note_zh": "NCDR feed 抓取失敗，無法判讀，不代表無警報或安全",
            "note_en": "NCDR feed fetch failed; unknown, never no alerts or safe",
        }),
        Err(e) => json!({
            "status": "upstream_error", "judgement": "unknown",
            "error": e.chars().take(200).collect::<String>(),
            "feed_entries": 0, "heat_alerts": [], "categories": [],
            "note_zh": "NCDR feed 抓取失敗，無法判讀，不代表無警報或安全",
            "note_en": "NCDR feed fetch failed; unknown, never no alerts or safe",
        }),
    }
}

async fn get_ncdr(state: &Arc<AppState>) -> Value {
    {
        let c = state.ncdr_cache.lock().unwrap();
        if let Some((t, v)) = &*c {
            if t.elapsed() < Duration::from_secs(CACHE_TTL_SECS) {
                return v.clone();
            }
        }
    }
    let v = fetch_ncdr().await;
    *state.ncdr_cache.lock().unwrap() = Some((Instant::now(), v.clone()));
    v
}

async fn api_ncdr(State(state): State<Arc<AppState>>) -> Json<Value> {
    Json(get_ncdr(&state).await)
}

// ---------------------------------------------------------------- guidance
async fn api_guidance() -> Json<Value> {
    Json(json!({
        "dengue": [
            { "title_zh": "巡、倒、清、刷（孳生源清除）",
              "title_en": "Inspect, empty, clean, scrub (remove breeding sites)",
              "body_zh": "每週巡視家戶內外積水容器，倒掉積水、清除不要的容器、刷洗容器內壁去除蟲卵；水桶、花瓶、盆栽底盤、廢輪胎、屋簷排水槽都是常見孳生源。",
              "body_en": "Weekly, inspect containers indoors and out, empty standing water, remove unwanted containers, and scrub inner walls to remove eggs; buckets, vases, plant saucers, old tyres and gutters are common breeding sites." },
            { "title_zh": "防蚊與個人防護",
              "title_en": "Mosquito bite prevention",
              "body_zh": "戶外活動穿淺色長袖衣褲，使用政府核可含 DEET、派卡瑞丁（Picaridin）或 IR-3535 的防蚊藥劑並依標示使用；住家裝紗窗紗門。",
              "body_en": "Wear light-coloured long sleeves and trousers outdoors; use government-approved repellents containing DEET, picaridin or IR-3535 as labelled; fit window and door screens at home." },
            { "title_zh": "疑似症狀儘速就醫",
              "title_en": "Seek care promptly for suspected symptoms",
              "body_zh": "發燒、頭痛、後眼窩痛、肌肉關節痛、出疹、噁心嘔吐等疑似登革熱症狀應儘速就醫，並告知旅遊與活動史；切勿自行服藥延誤。防疫專線 1922。",
              "body_en": "Fever, headache, pain behind the eyes, muscle or joint pain, rash, nausea or vomiting: seek care promptly and mention travel and activity history; do not delay with self-medication. Epidemic hotline 1922." },
            { "title_zh": "境外移入與旅遊警示",
              "title_en": "Imported cases and travel",
              "body_zh": "東南亞與南亞為主要境外移入來源；前往流行地區做好防蚊，返國後 2 週內出現發燒等症狀就醫並主動告知旅遊史。",
              "body_en": "Southeast and South Asia are the main sources of imported cases; prevent bites when travelling to endemic areas, and if fever develops within two weeks of return, seek care and volunteer your travel history." },
        ],
        "heat_levels": [
            { "id": "yellow", "color": "#f7d117",
              "name_zh": "黃色燈號", "name_en": "Yellow",
              "criteria_zh": "氣溫達 36°C 以上",
              "criteria_en": "Temperature reaches 36 C or above",
              "advice_zh": "減少戶外活動及勞動，避免劇烈運動、注意防曬、多補充水分、慎防熱傷害；室內保持通風涼爽；關懷老人、小孩、慢性病人與戶外工作者。",
              "advice_en": "Reduce outdoor activity and labour, avoid strenuous exercise, use sun protection, hydrate, and watch for heat injury; keep rooms ventilated and cool; check on older people, children, people with chronic illness and outdoor workers." },
            { "id": "orange", "color": "#f7941d",
              "name_zh": "橙色燈號", "name_en": "Orange",
              "criteria_zh": "氣溫達 38°C 以上，或 36°C 以上且持續 3 日以上",
              "criteria_en": "38 C or above, or 36 C or above for 3+ consecutive days",
              "advice_zh": "避免非必要的戶外活動、勞動及運動，注意防曬、多補充水分、慎防熱傷害；室內保持涼爽，採取降溫方法；關懷弱勢族群遠離高溫環境。",
              "advice_en": "Avoid unnecessary outdoor activity, labour and exercise; sun protection and hydration; keep indoor spaces cool with active cooling; help vulnerable people stay away from hot environments." },
            { "id": "red", "color": "#ed1c24",
              "name_zh": "紅色燈號", "name_en": "Red",
              "criteria_zh": "氣溫達 38°C 以上且持續 3 日以上",
              "criteria_en": "38 C or above for 3+ consecutive days",
              "advice_zh": "避免戶外活動，必要外出注意防曬、多補充水分、慎防熱傷害；進入室內並採取降溫方法；妥善安置老人、小孩、慢性病人與弱勢族群。",
              "advice_en": "Avoid outdoor activity; if you must go out, sun protection and hydration are essential; stay indoors with cooling; properly shelter older people, children, people with chronic illness and vulnerable groups." },
        ],
        "heat": [
            { "title_zh": "補水與降溫",
              "title_en": "Hydration and cooling",
              "body_zh": "主動定時補充水分與電解質，不要等口渴；穿寬鬆透氣淺色衣物，在陰涼通風處休息，必要時以濕毛巾、冰袋降溫。",
              "body_en": "Drink water and electrolytes on a schedule, not only when thirsty; wear loose, breathable, light clothing; rest in shade with airflow; cool with wet towels or ice packs if needed." },
            { "title_zh": "熱傷害警訊",
              "title_en": "Heat injury warning signs",
              "body_zh": "頭暈、噁心、心跳加速、體溫升高、皮膚乾熱或停止出汗、意識混亂可能是熱衰竭或中暑徵兆，應立即移至陰涼處降溫並撥打 119 就醫。",
              "body_en": "Dizziness, nausea, rapid heartbeat, rising body temperature, hot dry skin or stopped sweating, and confusion can signal heat exhaustion or heat stroke: move to shade, cool the person, and call 119." },
            { "title_zh": "高風險族群與戶外工作",
              "title_en": "High-risk groups and outdoor work",
              "body_zh": "老人、幼兒、慢性病人、服藥者與戶外工作者風險較高；戶外工作應避開正午高溫、輪替休息、提供遮蔭與飲水，雇主應依職業安全衛生規定採取熱危害預防措施。",
              "body_en": "Older people, young children, people with chronic illness or on medication, and outdoor workers are at higher risk; avoid midday heat, rotate rest breaks, and provide shade and drinking water; employers must apply occupational heat-hazard prevention measures." },
        ],
        "source_zh": "防治建議摘要整理自疾管署登革熱防治與氣象署高溫資訊燈號說明，正式內容以官方公告為準；本頁非醫療建議",
        "source_en": "Guidance summarised from Taiwan CDC dengue prevention and CWA heat-information levels; official announcements prevail; this page is not medical advice",
        "hotlines": [
            { "name_zh": "防疫專線", "name_en": "Epidemic hotline", "number": "1922" },
            { "name_zh": "緊急救護", "name_en": "Emergency", "number": "119" },
        ],
    }))
}

// ------------------------------------------------- time series + indicators
// Series are aggregated locally from the CDC latest-12-months file by onset
// date after case-level columns have already been dropped. Daily points run
// from the earliest to the latest onset in the payload (zero-filled between
// those dates); weekly points are 52 consecutive 7-day buckets ending on the
// latest onset; monthly points are the 12 calendar months ending with the
// latest-onset month. Dates after the latest onset are never zero-filled,
// because reporting lag would make them look falsely empty.
#[derive(Clone)]
struct SeriesDef {
    id: String,
    name_zh: String,
    name_en: String,
    unit: &'static str,
    granularity: &'static str,
    metric: &'static str,
    county: Option<String>,
}

fn series_defs() -> Vec<SeriesDef> {
    let mut defs = Vec::new();
    for (granularity, gran_zh, gran_en) in [
        ("daily", "每日", "Daily"),
        ("weekly", "每週", "Weekly"),
        ("monthly", "每月", "Monthly"),
    ] {
        for (metric, metric_zh, metric_en) in [
            ("total", "確定病例", "confirmed cases"),
            ("local", "本土病例", "local cases"),
            ("imported", "境外移入病例", "imported cases"),
        ] {
            defs.push(SeriesDef {
                id: format!("national_{granularity}_{metric}"),
                name_zh: format!("全國{gran_zh}{metric_zh}"),
                name_en: format!("National {gran_en} {metric_en}"),
                unit: "cases",
                granularity,
                metric,
                county: None,
            });
        }
        for (county, county_en, _, _) in COUNTIES {
            defs.push(SeriesDef {
                id: format!("county_{granularity}_local:{county}"),
                name_zh: format!("{county}{gran_zh}本土病例"),
                name_en: format!("{county_en} {gran_en} local cases"),
                unit: "cases",
                granularity,
                metric: "local",
                county: Some(county.to_string()),
            });
        }
    }
    defs
}

fn series_value(rows: &[CaseRow], def: &SeriesDef, start: i64, end: i64) -> i64 {
    rows.iter()
        .filter(|r| {
            def.county.as_deref().map(|c| r.county == c).unwrap_or(true)
                && match def.metric {
                    "local" => !r.imported,
                    "imported" => r.imported,
                    _ => true,
                }
                && r.onset_days.map(|d| d >= start && d <= end).unwrap_or(false)
        })
        .map(|r| r.cases)
        .sum()
}

fn series_points(rows: &[CaseRow], def: &SeriesDef) -> Vec<Value> {
    let onset: Vec<i64> = rows.iter().filter_map(|r| r.onset_days).collect();
    let (Some(earliest), Some(latest)) = (onset.iter().min().copied(), onset.iter().max().copied())
    else {
        return Vec::new();
    };
    let point = |start: i64, end: i64, date: String| {
        json!({
            "t": start * 86400 - 8 * 3600,
            "date": date,
            "period_start": fmt_days(start),
            "period_end": fmt_days(end),
            "value": series_value(rows, def, start, end),
        })
    };
    match def.granularity {
        "daily" => (earliest..=latest)
            .map(|d| point(d, d, fmt_days(d)))
            .collect(),
        "weekly" => (0..52)
            .rev()
            .map(|back| {
                let end = latest - back * 7;
                point(end - 6, end, fmt_days(end))
            })
            .collect(),
        _ => {
            let (latest_year, latest_month, _) = days_to_ymd(latest);
            (0..12)
                .rev()
                .map(|back| {
                    let idx = latest_year * 12 + (latest_month as i64 - 1) - back;
                    let year = idx.div_euclid(12);
                    let month = (idx.rem_euclid(12) + 1) as u32;
                    let start = days_from_civil(year, month, 1);
                    let next_idx = idx + 1;
                    let next = days_from_civil(
                        next_idx.div_euclid(12),
                        (next_idx.rem_euclid(12) + 1) as u32,
                        1,
                    );
                    point(start, (next - 1).min(latest), format!("{year:04}-{month:02}"))
                })
                .collect()
        }
    }
}

fn series_stats(points: &[Value], granularity: &str) -> Value {
    let values: Vec<i64> = points
        .iter()
        .filter_map(|p| p["value"].as_i64())
        .collect();
    if values.is_empty() {
        return json!({
            "points": 0, "sum": null, "min": null, "max": null, "mean": null,
            "first": null, "last": null, "change": null, "trend": "cannot_judge",
            "recent_window_sum": null, "previous_window_sum": null,
        });
    }
    let window = match granularity {
        "daily" => 30,
        "weekly" => 4,
        _ => 3,
    }
    .min(values.len());
    let recent: i64 = values[values.len() - window..].iter().sum();
    let previous: Option<i64> = if values.len() >= window * 2 {
        Some(values[values.len() - window * 2..values.len() - window].iter().sum())
    } else {
        None
    };
    let trend = match previous {
        Some(p) if recent > p => "rising",
        Some(p) if recent < p => "falling",
        Some(_) => "flat",
        None => "cannot_judge",
    };
    json!({
        "points": values.len(),
        "sum": values.iter().sum::<i64>(),
        "min": values.iter().min(),
        "max": values.iter().max(),
        "mean": (values.iter().sum::<i64>() as f64 / values.len() as f64 * 10.0).round() / 10.0,
        "first": values.first(),
        "last": values.last(),
        "change": values.last().unwrap() - values.first().unwrap(),
        "trend": trend,
        "recent_window_points": window,
        "recent_window_sum": recent,
        "previous_window_sum": previous,
    })
}

fn ts_note() -> (&'static str, &'static str) {
    (
        "歷線由疾管署近12個月每日確定病例依發病日於本機聚合（個案細粒度欄位解析時已丟棄）；每日序列僅至資料最新發病日，之後不補零，避免通報時間差造成假性空白。抓取失敗時無法判讀，不代表無疫情或安全；近期資料可能因通報與研判續增。",
        "Series are locally aggregated by onset date from Taiwan CDC daily confirmed cases for the latest 12 months (case-level columns are dropped at parse time). Daily points stop at the latest onset in the payload and are never zero-filled after it, so reporting lag cannot create a false gap. A failed fetch means cannot judge, never no outbreak or safe; recent periods may still rise as reports are confirmed.",
    )
}

#[derive(Deserialize)]
struct TsQuery {
    series: Option<String>,
    limit: Option<usize>,
}

async fn api_timeseries(State(state): State<Arc<AppState>>, Query(q): Query<TsQuery>) -> Response {
    let data = get_dengue(&state, false).await;
    let defs = series_defs();
    let (note_zh, note_en) = ts_note();
    let known = data.status == "ok";
    if let Some(id) = q.series.as_deref().filter(|s| !s.is_empty()) {
        let Some(def) = defs.iter().find(|d| d.id == id) else {
            return (StatusCode::NOT_FOUND, Json(json!({
                "status": "unknown_series", "judgement": "cannot_judge", "series": id,
                "error": "unknown series id; GET /api/timeseries lists the catalog",
                "note_zh": note_zh, "note_en": note_en,
                "official_site": "https://www.cdc.gov.tw",
            }))).into_response();
        };
        let mut points = if known { series_points(&data.rows, def) } else { Vec::new() };
        let stats = series_stats(&points, def.granularity);
        let limit = q.limit.unwrap_or(1000).clamp(1, 1000);
        if points.len() > limit {
            points.drain(..points.len() - limit);
        }
        return Json(json!({
            "status": if known { "ok" } else { "cannot_judge" },
            "judgement": if known { "known" } else { "cannot_judge" },
            "data_status": data.status,
            "series": def.id, "name_zh": def.name_zh, "name_en": def.name_en,
            "unit": def.unit, "granularity": def.granularity, "metric": def.metric,
            "county": def.county,
            "county_en": def.county.as_deref().map(county_en),
            "source_zh": "疾管署開放資料 Dengue_Daily_last12m.csv（本機依發病日聚合）",
            "source_en": "Taiwan CDC open data Dengue_Daily_last12m.csv (locally aggregated by onset date)",
            "points": points, "stats": stats,
            "note_zh": note_zh, "note_en": note_en,
            "official_site": "https://www.cdc.gov.tw",
        })).into_response();
    }
    let catalog: Vec<Value> = defs
        .iter()
        .map(|d| {
            let points = if known { series_points(&data.rows, d) } else { Vec::new() };
            json!({
                "id": d.id, "name_zh": d.name_zh, "name_en": d.name_en,
                "unit": d.unit, "granularity": d.granularity, "metric": d.metric,
                "county": d.county, "county_en": d.county.as_deref().map(county_en),
                "points": points.len(),
                "judgement": if known { "known" } else { "cannot_judge" },
                "first_date": points.first().map(|p| p["date"].clone()),
                "last_date": points.last().map(|p| p["date"].clone()),
                "query": format!("/api/timeseries?series={}", url_encode(&d.id)),
                "csv": format!("/api/timeseries.csv?series={}", url_encode(&d.id)),
            })
        })
        .collect();
    Json(json!({
        "status": if known { "ok" } else { "cannot_judge" },
        "judgement": if known { "known" } else { "cannot_judge" },
        "data_status": data.status, "fetched_at": data.fetched_at,
        "series": catalog, "note_zh": note_zh, "note_en": note_en,
        "official_site": "https://www.cdc.gov.tw",
    })).into_response()
}

async fn api_timeseries_csv(State(state): State<Arc<AppState>>, Query(q): Query<TsQuery>) -> Response {
    let data = get_dengue(&state, false).await;
    let defs = series_defs();
    let selected: Vec<&SeriesDef> = match q.series.as_deref().filter(|s| !s.is_empty()) {
        Some(id) => {
            if !defs.iter().any(|d| d.id == id) {
                return (StatusCode::NOT_FOUND,
                    [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
                    "unknown series id; GET /api/timeseries lists the catalog\n").into_response();
            }
            defs.iter().filter(|d| d.id == id).collect()
        }
        None => defs.iter().collect(),
    };
    let mut out = String::from("series,date,period_start,period_end,timestamp_epoch,value,unit\n");
    if data.status == "ok" {
        for def in selected {
            let mut points = series_points(&data.rows, def);
            let limit = q.limit.unwrap_or(1000).clamp(1, 1000);
            if points.len() > limit {
                points.drain(..points.len() - limit);
            }
            for p in points {
                out.push_str(&format!("{},{},{},{},{},{},{}\n",
                    csv_escape(&def.id),
                    csv_escape(p["date"].as_str().unwrap_or("")),
                    csv_escape(p["period_start"].as_str().unwrap_or("")),
                    csv_escape(p["period_end"].as_str().unwrap_or("")),
                    p["t"], p["value"], csv_escape(def.unit)));
            }
        }
    }
    ([(header::CONTENT_TYPE, "text/csv; charset=utf-8")], out).into_response()
}

fn indicator(
    id: &str,
    name_zh: &str,
    name_en: &str,
    value: Option<f64>,
    unit: &str,
    detail_zh: String,
    detail_en: String,
) -> Value {
    json!({
        "id": id, "name_zh": name_zh, "name_en": name_en,
        "value": value.map(|v| (v * 10.0).round() / 10.0), "unit": unit,
        "judgement": if value.is_some() { "known" } else { "cannot_judge" },
        "detail_zh": detail_zh, "detail_en": detail_en,
    })
}

fn build_indicators(data: &DengueData, heat: &Value, ncdr: &Value, today: i64, now: i64) -> Value {
    let rows = &data.rows;
    let known = data.status == "ok";
    let cj_zh = "疾管署資料抓取失敗：無法判讀，不代表無疫情、安全或官方警戒狀態".to_string();
    let cj_en = "CDC data fetch failed: cannot judge; never no outbreak, safe, or an official alert state".to_string();
    let total: i64 = rows.iter().map(|r| r.cases).sum();
    let local: i64 = rows.iter().filter(|r| !r.imported).map(|r| r.cases).sum();
    let imported = total - local;
    let in_window = |start_offset: i64, end_offset: i64, local_only: bool| -> i64 {
        rows.iter()
            .filter(|r| {
                (!local_only || !r.imported)
                    && r.onset_days
                        .map(|d| today - d >= start_offset && today - d <= end_offset && d <= today)
                        .unwrap_or(false)
            })
            .map(|r| r.cases)
            .sum()
    };
    // Anchor 7-day momentum on the latest onset in the payload, not today:
    // anchoring on today would turn reporting lag into a false decline.
    let latest_onset = rows.iter().filter_map(|r| r.onset_days).max();
    let anchor = latest_onset.unwrap_or(today);
    let anchored_local = |start_offset: i64, end_offset: i64| -> i64 {
        rows.iter()
            .filter(|r| {
                !r.imported
                    && r.onset_days
                        .map(|d| anchor - d >= start_offset && anchor - d <= end_offset)
                        .unwrap_or(false)
            })
            .map(|r| r.cases)
            .sum()
    };
    let local_7d = anchored_local(0, 6);
    let previous_local_7d = anchored_local(7, 13);
    let counties = summarize_counties(rows, today);
    let counties_with_local_30d = counties.iter().filter(|c| c.local_30d > 0).count();
    let mut attention = serde_json::Map::new();
    for level in ["none_recorded", "watch", "elevated", "high"] {
        attention.insert(
            level.into(),
            json!(counties.iter().filter(|c| c.attention == level).count()),
        );
    }
    let mut attention_ind = indicator(
        "attention_distribution",
        "縣市關注等級分布",
        "Counties by attention level",
        if known {
            Some(counties.iter().filter(|c| c.attention != "none_recorded").count() as f64)
        } else {
            None
        },
        "counties",
        if known {
            "本機啟發式（近30日本土病例），非疾管署官方分級；無紀錄不代表安全".into()
        } else {
            cj_zh.clone()
        },
        if known {
            "Local heuristic from local cases in the last 30 days, not an official CDC grading; none recorded never means safe".into()
        } else {
            cj_en.clone()
        },
    );
    attention_ind["distribution"] = Value::Object(attention);
    let top = counties.first();
    let onset_cases: i64 = rows
        .iter()
        .filter(|r| r.onset_days.is_some())
        .map(|r| r.cases)
        .sum();
    let serotype_specified: i64 = rows
        .iter()
        .filter(|r| !r.serotype.trim().is_empty())
        .map(|r| r.cases)
        .sum();
    let pct = |part: i64, whole: i64| -> Option<f64> {
        if known && whole > 0 {
            Some(part as f64 * 100.0 / whole as f64)
        } else {
            None
        }
    };
    let heat_known = heat["judgement"].as_str() == Some("known");
    let heat_alerts = heat["heat_alerts"].as_array().map(|a| a.len());
    let ncdr_known = ncdr["judgement"].as_str() == Some("known");
    let ncdr_alerts = ncdr["heat_alerts"].as_array().map(|a| a.len());
    let indicators = vec![
        indicator("total_cases_12m", "近12月確定病例", "Confirmed cases, last 12 months",
            if known { Some(total as f64) } else { None }, "cases",
            if known { "依發病日彙總之疾管署近12個月資料".into() } else { cj_zh.clone() },
            if known { "Taiwan CDC latest-12-months data aggregated by onset date".into() } else { cj_en.clone() }),
        indicator("local_cases_12m", "近12月本土病例", "Local cases, last 12 months",
            if known { Some(local as f64) } else { None }, "cases",
            if known { "非境外移入病例".into() } else { cj_zh.clone() },
            if known { "Cases not classified as imported".into() } else { cj_en.clone() }),
        indicator("imported_cases_12m", "近12月境外移入病例", "Imported cases, last 12 months",
            if known { Some(imported as f64) } else { None }, "cases",
            if known { "境外移入病例".into() } else { cj_zh.clone() },
            if known { "Cases classified as imported".into() } else { cj_en.clone() }),
        indicator("local_30d", "近30日本土病例", "Local cases, last 30 days",
            if known { Some(in_window(0, 29, true) as f64) } else { None }, "cases",
            if known { "以今日（台北時間）往前30日、依發病日；近期可能續增".into() } else { cj_zh.clone() },
            if known { "Last 30 days from today (Taipei) by onset date; recent counts may still rise".into() } else { cj_en.clone() }),
        indicator("local_90d", "近90日本土病例", "Local cases, last 90 days",
            if known { Some(in_window(0, 89, true) as f64) } else { None }, "cases",
            if known { "以今日（台北時間）往前90日、依發病日".into() } else { cj_zh.clone() },
            if known { "Last 90 days from today (Taipei) by onset date".into() } else { cj_en.clone() }),
        indicator("total_30d", "近30日確定病例", "Confirmed cases, last 30 days",
            if known { Some(in_window(0, 29, false) as f64) } else { None }, "cases",
            if known { "本土與境外移入合計".into() } else { cj_zh.clone() },
            if known { "Local and imported cases combined".into() } else { cj_en.clone() }),
        indicator("local_7d", "最新發病日前7日本土病例", "Local cases, 7 days to latest onset",
            if known { Some(local_7d as f64) } else { None }, "cases",
            if known { format!("以資料最新發病日為錨點，前7日 {} 例；避免通報時間差造成假性下降", previous_local_7d) } else { cj_zh.clone() },
            if known { format!("Anchored on the latest onset in the data; previous 7 days: {} cases. Anchoring avoids a false decline from reporting lag", previous_local_7d) } else { cj_en.clone() }),
        indicator("local_7d_momentum_pct", "本土病例7日動能", "Local-case 7-day momentum",
            if known && previous_local_7d > 0 {
                Some((local_7d - previous_local_7d) as f64 * 100.0 / previous_local_7d as f64)
            } else { None }, "%",
            if known && previous_local_7d > 0 {
                format!("以最新發病日為錨點，近7日 {} 例對前7日 {} 例之變化；非官方警戒指標", local_7d, previous_local_7d)
            } else if known {
                "前7日本土病例為0，百分比無法判讀；不代表無風險".into()
            } else { cj_zh.clone() },
            if known && previous_local_7d > 0 {
                format!("Anchored on the latest onset: change from {} cases in the previous 7 days to {} in the last 7 days; not an official alert indicator", previous_local_7d, local_7d)
            } else if known {
                "Previous 7 days had zero local cases, so a percentage cannot be judged; never means no risk".into()
            } else { cj_en.clone() }),
        indicator("imported_share_pct", "境外移入占比", "Imported share",
            pct(imported, total), "%",
            if known { "近12月境外移入病例占確定病例比例".into() } else { cj_zh.clone() },
            if known { "Imported share of confirmed cases in the last 12 months".into() } else { cj_en.clone() }),
        indicator("counties_with_local_30d", "近30日有本土病例縣市", "Counties with local cases in last 30 days",
            if known { Some(counties_with_local_30d as f64) } else { None }, "counties",
            if known { "22縣市中近30日至少1例本土病例者；其餘為無紀錄，不代表安全".into() } else { cj_zh.clone() },
            if known { "Of 22 counties, those with at least one local case in the last 30 days; the rest have none recorded, never safe".into() } else { cj_en.clone() }),
        attention_ind,
        indicator("top_county_local_30d", "最高縣市近30日本土病例", "Highest county local cases, last 30 days",
            if known { top.map(|c| c.local_30d as f64) } else { None }, "cases",
            match top {
                Some(c) if known && c.local_30d > 0 => format!("{}（{}）", c.county, c.county_en),
                Some(_) if known => "各縣市近30日皆無本土病例紀錄，不代表無傳播風險".into(),
                _ => cj_zh.clone(),
            },
            match top {
                Some(c) if known && c.local_30d > 0 => c.county_en.clone(),
                Some(_) if known => "No county has a local case recorded in the last 30 days; never means no transmission risk".into(),
                _ => cj_en.clone(),
            }),
        indicator("latest_onset_age_days", "最新發病日距今天數", "Days since latest onset",
            if known { latest_onset.map(|d| (today - d).max(0) as f64) } else { None }, "days",
            match latest_onset {
                Some(d) if known => format!("最新發病日 {}；含通報與研判時間差", fmt_days(d)),
                _ => cj_zh.clone(),
            },
            match latest_onset {
                Some(d) if known => format!("Latest onset {}; includes reporting and confirmation lag", fmt_days(d)),
                _ => cj_en.clone(),
            }),
        indicator("onset_date_completeness_pct", "發病日完整度", "Onset-date completeness",
            pct(onset_cases, total), "%",
            if known { format!("{}/{} 例有可解析發病日", onset_cases, total) } else { cj_zh.clone() },
            if known { format!("{}/{} cases have a parseable onset date", onset_cases, total) } else { cj_en.clone() }),
        indicator("serotype_specified_share_pct", "血清型註明占比", "Serotype-specified share",
            pct(serotype_specified, total), "%",
            if known { format!("{}/{} 例有血清型資料", serotype_specified, total) } else { cj_zh.clone() },
            if known { format!("{}/{} cases carry serotype data", serotype_specified, total) } else { cj_en.clone() }),
        indicator("townships_with_cases", "有病例紀錄鄉鎮數", "Townships with recorded cases",
            if known { Some(summarize_townships(rows, 10000).len() as f64) } else { None }, "townships",
            if known { "近12月聚合統計；不呈現村里或個案位置".into() } else { cj_zh.clone() },
            if known { "Aggregated over the last 12 months; no village or case locations are shown".into() } else { cj_en.clone() }),
        indicator("data_age_secs", "疾管署資料新鮮度（距抓取秒數）", "CDC data freshness (seconds since fetch)",
            if known { data.fetched_at.map(|f| (now - f).max(0) as f64) } else { None }, "s",
            if known { "本機快取10分鐘；上游發布與通報仍有時間差".into() } else { cj_zh.clone() },
            if known { "Cached locally for 10 minutes; upstream publication and reporting lag still apply".into() } else { cj_en.clone() }),
        indicator("cwa_heat_alert_count", "CWA 高溫特報項目", "CWA heat-warning items",
            if heat_known { heat_alerts.map(|n| n as f64) } else { None }, "alerts",
            if heat_known {
                "氣象署 W-C0033-005 本機解析項目；正式警戒以氣象署公告為準".into()
            } else {
                "無金鑰、抓取失敗或未解析到特報項目：無法判讀，不代表無高溫風險".into()
            },
            if heat_known {
                "Locally parsed CWA W-C0033-005 items; official CWA announcements prevail".into()
            } else {
                "No key, fetch failure, or no parsed warning item: cannot judge, never no heat risk".into()
            }),
        indicator("cwa_max_heat_index", "CWA 最高熱傷害指數", "CWA maximum heat-injury index",
            heat["max_heat_index"].as_f64(), "index",
            if heat["max_heat_index"].is_number() {
                "氣象署 M-A0085-001 本機解析最高值".into()
            } else {
                "無金鑰或無可解析指數：無法判讀，不代表無熱傷害風險".into()
            },
            if heat["max_heat_index"].is_number() {
                "Highest locally parsed value from CWA M-A0085-001".into()
            } else {
                "No key or no parseable index: cannot judge, never no heat-injury risk".into()
            }),
        indicator("ncdr_heat_alert_count", "NCDR 高溫類警報", "NCDR heat alerts",
            if ncdr_known { ncdr_alerts.map(|n| n as f64) } else { None }, "alerts",
            if ncdr_known {
                "NCDR 民生示警 feed 中高溫／熱傷害類項目".into()
            } else {
                "feed 無高溫類項目或抓取失敗：無法判讀，不代表無高溫風險或安全".into()
            },
            if ncdr_known {
                "Heat-category entries in the NCDR public-alert feed".into()
            } else {
                "No heat entry in the feed or fetch failed: cannot judge, never no heat risk or safe".into()
            }),
    ];
    json!({
        "status": if known { "ok" } else { "cannot_judge" },
        "judgement": if known { "known" } else { "cannot_judge" },
        "data_status": data.status,
        "heat_status": heat["status"],
        "ncdr_status": ncdr["status"],
        "fetched_at": data.fetched_at,
        "today_taipei": fmt_days(today),
        "latest_onset": latest_onset.map(fmt_days),
        "indicators": indicators,
        "note_zh": "指標為本機彙總（疾管署近12月病例、CWA 選配高溫資料與 NCDR feed），非官方警戒或醫療建議；無資料、無金鑰或 feed 無項目一律無法判讀，不代表無疫情、無高溫風險或安全。正式資訊以疾管署與氣象署公告為準，防疫專線1922、熱傷害警訊119。",
        "note_en": "Indicators are local aggregates (Taiwan CDC latest-12-months cases, optional CWA heat data, and the NCDR feed), not official alerts or medical advice. Missing data, a missing key, or an empty feed category is always cannot-judge, never no outbreak, no heat risk, or safe. Official CDC and CWA announcements prevail; epidemic hotline 1922, heat-injury emergencies 119.",
        "official_site": "https://www.cdc.gov.tw",
        "official_heat_site": "https://www.cwa.gov.tw",
    })
}

async fn api_indicators(State(state): State<Arc<AppState>>) -> Json<Value> {
    let data = get_dengue(&state, false).await;
    let heat = get_heat(&state).await;
    let ncdr = get_ncdr(&state).await;
    Json(build_indicators(&data, &heat, &ncdr, today_taipei_days(), now_epoch()))
}

// -------------------------------------------------------------------- APIs
async fn api_dengue(State(state): State<Arc<AppState>>) -> Json<Value> {
    Json(dengue_json(&get_dengue(&state, false).await))
}

async fn api_refresh(State(state): State<Arc<AppState>>) -> Json<Value> {
    *state.heat_cache.lock().unwrap() = None;
    *state.ncdr_cache.lock().unwrap() = None;
    Json(dengue_json(&get_dengue(&state, true).await))
}

#[derive(Deserialize)]
struct TrendQuery {
    county: Option<String>,
}

async fn api_trend(
    State(state): State<Arc<AppState>>,
    Query(q): Query<TrendQuery>,
) -> Json<Value> {
    let data = get_dengue(&state, false).await;
    let today = today_taipei_days();
    let county = q.county.as_deref().map(normalize_county)
        .filter(|c| !c.is_empty());
    Json(json!({
        "status": data.status,
        "judgement": if data.status == "ok" { "known" } else { "unknown" },
        "county": county,
        "county_en": county.as_deref().map(county_en),
        "monthly": monthly_trend(&data.rows, county.as_deref(), today),
        "weekly": weekly_trend(&data.rows, county.as_deref(), today),
        "note_zh": "依發病日彙總（近12個月資料）；通報與研判有時間差，近期週別可能續增。無資料或抓取失敗時趨勢為無法判讀，不代表無疫情",
        "note_en": "Aggregated by onset date (latest-12-months data); reporting and confirmation lag means recent weeks may still rise. Missing data or a failed fetch means unknown, never no outbreak",
    }))
}

#[derive(Deserialize)]
struct ExportQuery {
    #[serde(rename = "type")]
    kind: Option<String>,
    county: Option<String>,
}

async fn api_export_csv(
    State(state): State<Arc<AppState>>,
    Query(q): Query<ExportQuery>,
) -> Response {
    let data = get_dengue(&state, false).await;
    let today = today_taipei_days();
    let out = match q.kind.as_deref() {
        Some("trend") => {
            let county = q.county.as_deref().map(normalize_county).filter(|c| !c.is_empty());
            let mut s = String::from("month,county,county_en,local,imported,total\n");
            for m in monthly_trend(&data.rows, county.as_deref(), today) {
                s.push_str(&format!("{},{},{},{},{},{}\n",
                    m["month"].as_str().unwrap_or(""),
                    csv_escape(county.as_deref().unwrap_or("全國")),
                    csv_escape(county.as_deref().map(county_en).as_deref().unwrap_or("Taiwan")),
                    m["local"], m["imported"], m["total"]));
            }
            s
        }
        Some("townships") => {
            let mut s = String::from("county,county_en,township,total,local,imported\n");
            for t in summarize_townships(&data.rows, 500) {
                s.push_str(&format!("{},{},{},{},{},{}\n",
                    csv_escape(&t.county), csv_escape(&t.county_en),
                    csv_escape(&t.township), t.total, t.local, t.imported));
            }
            s
        }
        _ => {
            let mut s = String::from(
                "county,county_en,total,local,imported,local_30d,local_90d,total_30d,attention,latest_onset,lat,lon\n");
            for c in summarize_counties(&data.rows, today) {
                s.push_str(&format!("{},{},{},{},{},{},{},{},{},{},{},{}\n",
                    csv_escape(&c.county), csv_escape(&c.county_en),
                    c.total, c.local, c.imported, c.local_30d, c.local_90d, c.total_30d,
                    csv_escape(&c.attention),
                    csv_escape(c.latest_onset.as_deref().unwrap_or("")),
                    c.lat.map(|x| x.to_string()).unwrap_or_default(),
                    c.lon.map(|x| x.to_string()).unwrap_or_default()));
            }
            s
        }
    };
    ([(header::CONTENT_TYPE, "text/csv; charset=utf-8")], out).into_response()
}

async fn api_rules(State(state): State<Arc<AppState>>) -> Json<Value> {
    let data = get_dengue(&state, false).await;
    let counties = summarize_counties(&data.rows, today_taipei_days());
    let rules = state.rules.lock().unwrap().clone();
    let list: Vec<Value> = rules.iter().map(|r| json!({
        "id": r.id, "county": r.county, "county_en": county_en(&r.county),
        "threshold": r.threshold, "created_at": r.created_at,
        "state": rule_state(r, &counties, data.status == "ok"),
        "local_30d": counties.iter().find(|c| c.county == r.county).map(|c| c.local_30d),
    })).collect();
    Json(json!({
        "rules": list,
        "data_status": data.status,
        "note_zh": "訂閱規則 demo：僅在本機比對縣市近30日本土病例數是否達門檻，不實際推播；無資料時狀態為無法判讀。實際推播範例見 telegram/",
        "note_en": "Subscription-rule demo: local threshold check against county local cases in the last 30 days only, no real push; no data means unknown. See telegram/ for a push example.",
    }))
}

#[derive(Deserialize)]
struct RuleInput {
    county: String,
    threshold: i64,
}

async fn api_rules_add(
    State(state): State<Arc<AppState>>,
    Json(input): Json<RuleInput>,
) -> Response {
    let county = normalize_county(&input.county);
    if county.is_empty() || county.chars().count() > 20 || !(1..=10000).contains(&input.threshold) {
        return (StatusCode::BAD_REQUEST, Json(json!({
            "error": "county required (<=20 chars); threshold must be 1..=10000",
        }))).into_response();
    }
    let rule = Rule {
        id: format!("{}-{}", now_epoch(), county),
        county,
        threshold: input.threshold,
        created_at: now_epoch(),
    };
    {
        let mut rules = state.rules.lock().unwrap();
        rules.push(rule.clone());
        if rules.len() > 100 {
            let excess = rules.len() - 100;
            rules.drain(..excess);
        }
        save_json("subscriptions.json", &*rules);
    }
    Json(json!({ "added": rule })).into_response()
}

#[derive(Deserialize)]
struct RuleDelete {
    id: String,
}

async fn api_rules_delete(
    State(state): State<Arc<AppState>>,
    Json(input): Json<RuleDelete>,
) -> Json<Value> {
    let mut rules = state.rules.lock().unwrap();
    let before = rules.len();
    rules.retain(|r| r.id != input.id);
    let removed = before - rules.len();
    save_json("subscriptions.json", &*rules);
    Json(json!({ "removed": removed }))
}

async fn healthz() -> Json<Value> {
    Json(json!({ "status": "ok", "service": "taiwan-dengue-heat", "version": env!("CARGO_PKG_VERSION") }))
}

async fn index() -> Html<&'static str> { Html(INDEX) }


// ---- Batch B flagship rollout: local AI gate + evidence ----
fn ai_gate_b() -> &'static std::sync::atomic::AtomicBool {
    static GATE: std::sync::OnceLock<std::sync::atomic::AtomicBool> = std::sync::OnceLock::new();
    GATE.get_or_init(|| std::sync::atomic::AtomicBool::new(
        std::env::var("AI_ENABLED").map(|v| v.trim() != "0").unwrap_or(true)))
}
fn ai_enabled_b() -> bool { ai_gate_b().load(std::sync::atomic::Ordering::Relaxed) }
async fn ai_status_h() -> axum::Json<serde_json::Value> {
    axum::Json(ai_feature::status(ai_enabled_b(), "127.0.0.1:11434"))
}
async fn ai_start_h() -> axum::Json<serde_json::Value> {
    ai_gate_b().store(true, std::sync::atomic::Ordering::Relaxed);
    axum::Json(ai_feature::status(ai_enabled_b(), "127.0.0.1:11434"))
}
async fn ai_stop_h() -> axum::Json<serde_json::Value> {
    ai_gate_b().store(false, std::sync::atomic::Ordering::Relaxed);
    axum::Json(ai_feature::status(false, "127.0.0.1:11434"))
}
async fn ai_task_h(axum::Json(req): axum::Json<serde_json::Value>) -> axum::Json<serde_json::Value> {
    let enabled = ai_enabled_b();
    axum::Json(tokio::task::spawn_blocking(move || {
        ai_feature::run_task(enabled, &req, "dengue cases and heat warnings; no key means cannot_judge", "127.0.0.1:11434")
    }).await.unwrap_or_else(|_| serde_json::json!({"status":"cannot_judge","cannot_judge":true,"reason":"task_panicked"})))
}
async fn evidence_h() -> axum::Json<serde_json::Value> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs()).unwrap_or(0);
    axum::Json(serde_json::json!({
        "service": "taiwan-dengue-heat",
        "evidence_status": "partial",
        "provenance_zh": "資料來源清單見 README.md 與 docs/API.md；本服務未儲存逐筆來源紀錄，未記錄者為 cannot_judge，不代表安全/正常/合格",
        "provenance_en": "Sources are listed in README.md and docs/API.md; per-record provenance is not stored by this service and unrecorded provenance is cannot_judge, never safe",
        "per_record_provenance": "cannot_judge",
        "ai_status_endpoint": "/api/ai/status",
        "generated_at_unix": now
    }))
}

#[tokio::main]
async fn main() {
    let rules: Vec<Rule> = load_json("subscriptions.json");
    let state = Arc::new(AppState {
        dengue_cache: Mutex::new(None),
        heat_cache: Mutex::new(None),
        ncdr_cache: Mutex::new(None),
        rules: Mutex::new(rules),
        last_activity: Mutex::new(Instant::now()),
    });
    let activity_state = state.clone();
    let app = Router::new()
        .route("/", get(index))
        .route("/api/ai/status", axum::routing::get(ai_status_h))
        .route("/api/ai/start", axum::routing::post(ai_start_h))
        .route("/api/ai/stop", axum::routing::post(ai_stop_h))
        .route("/api/ai/task", axum::routing::post(ai_task_h))
        .route("/api/evidence", axum::routing::get(evidence_h))
        .route("/healthz", get(healthz))
        .route("/api/dengue", get(api_dengue))
        .route("/api/refresh", post(api_refresh))
        .route("/api/trend", get(api_trend))
        .route("/api/timeseries", get(api_timeseries))
        .route("/api/timeseries.csv", get(api_timeseries_csv))
        .route("/api/indicators", get(api_indicators))
        .route("/api/heat", get(api_heat))
        .route("/api/ncdr", get(api_ncdr))
        .route("/api/guidance", get(api_guidance))
        .route("/api/subscriptions", get(api_rules).post(api_rules_add))
        .route("/api/subscriptions/delete", post(api_rules_delete))
        .route("/api/export.csv", get(api_export_csv))
        .layer(axum::middleware::from_fn(move |req: axum::extract::Request, next: axum::middleware::Next| {
            let st = activity_state.clone();
            async move {
                *st.last_activity.lock().unwrap() = Instant::now();
                next.run(req).await
            }
        }))
        .with_state(state.clone());

    // systemd socket activation (fd 3) or direct bind 127.0.0.1:8935
    let addr = service_core::bind_from_env(8935);
    let listener = match service_core::runtime::make_listener(&addr).await {
        Ok(v) => v,
        Err(e) => { eprintln!("error: cannot bind {addr}: {e} (address already in use or invalid; set PORT or BIND_ADDR to a free address)"); std::process::exit(1); }
    };
    eprintln!("taiwan-dengue-heat listening on {:?}", listener.local_addr());

    let idle_secs: u64 = std::env::var("IDLE_TIMEOUT_SECS").ok()
        .and_then(|s| s.parse().ok()).unwrap_or(600);
    if idle_secs > 0 {
        let st = state.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(10)).await;
                if st.last_activity.lock().unwrap().elapsed() > Duration::from_secs(idle_secs) {
                    eprintln!("idle {idle_secs}s, exiting for socket activation");
                    std::process::exit(0);
                }
            }
        });
    }
    if let Err(e) = axum::serve(listener, app).await { eprintln!("error: server failed: {e}"); std::process::exit(1); }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\u{feff}發病日,個案研判日,通報日,性別,年齡層,居住縣市,居住鄉鎮,居住村里,最小統計區,最小統計區中心點X,最小統計區中心點Y,一級統計區,二級統計區,感染縣市,感染鄉鎮,感染村里,是否境外移入,感染國家,確定病例數,居住村里代碼,感染村里代碼,血清型,內政部居住縣市代碼,內政部居住鄉鎮代碼,內政部感染縣市代碼,內政部感染鄉鎮代碼\n\
2026/12/20,2026/12/22,2026/12/22,M,55-59,高雄市,鼓山區,某里,A6400-0001-00,120.27,22.66,,,,,,否,,1,,,,第二型,64,6401,,\n\
2026/12/21,2026/12/23,2026/12/23,F,30-34,高雄市,苓雅區,某里,A6400-0002-00,120.31,22.62,,,,,,否,,1,,,,第二型,64,6402,,\n\
2026/11/01,2026/11/03,2026/11/03,M,40-44,臺北市,大安區,某里,A6300-0001-00,121.54,25.02,,,,,,是,越南,1,,,,,63,6301,,\n\
2025/06/01,,2025/06/05,F,20-24,台南市,東區,,,,,,,,,,是,菲律賓,2,,,,第一型,67,6701,,\n";

    #[test]
    fn parse_drops_personal_fields_and_normalizes() {
        let rows = parse_dengue_csv(SAMPLE);
        assert_eq!(rows.len(), 4);
        // 臺北市 normalized to 台北市; case counts honoured.
        assert_eq!(rows[2].county, "台北市");
        assert!(rows[2].imported);
        assert_eq!(rows[3].cases, 2);
        // Debug output must not contain village / statistical-area / gender data.
        let dbg = format!("{rows:?}");
        assert!(!dbg.contains("某里"));
        assert!(!dbg.contains("A6400"));
        assert!(!dbg.contains("55-59"));
    }

    #[test]
    fn county_summary_windows_and_attention() {
        let rows = parse_dengue_csv(SAMPLE);
        let today = parse_date_days("2026/12/26").unwrap();
        let cs = summarize_counties(&rows, today);
        assert_eq!(cs.len(), 22);
        let kh = cs.iter().find(|c| c.county == "高雄市").unwrap();
        assert_eq!(kh.local, 2);
        assert_eq!(kh.local_30d, 2);
        assert_eq!(kh.attention, "watch");
        assert_eq!(kh.latest_onset.as_deref(), Some("2026/12/21"));
        let tp = cs.iter().find(|c| c.county == "台北市").unwrap();
        assert_eq!(tp.imported, 1);
        assert_eq!(tp.local_30d, 0);
        assert_eq!(tp.attention, "none_recorded");
        // Counties with no records at all are still listed, never "safe".
        let km = cs.iter().find(|c| c.county == "金門縣").unwrap();
        assert_eq!(km.total, 0);
        assert_eq!(km.attention, "none_recorded");
        assert_eq!(attention_level(0), "none_recorded");
        assert_eq!(attention_level(3), "elevated");
        assert_eq!(attention_level(10), "high");
    }

    #[test]
    fn trend_monthly_and_weekly() {
        let rows = parse_dengue_csv(SAMPLE);
        let today = parse_date_days("2026/12/26").unwrap();
        let m = monthly_trend(&rows, None, today);
        assert_eq!(m.len(), 12);
        assert_eq!(m[11]["month"], "2026-12");
        assert_eq!(m[11]["local"], 2);
        assert_eq!(m[10]["imported"], 1);
        let mk = monthly_trend(&rows, Some("高雄市"), today);
        assert_eq!(mk[11]["total"], 2);
        assert_eq!(mk[10]["total"], 0);
        let w = weekly_trend(&rows, None, today);
        assert_eq!(w.len(), 26);
        assert_eq!(w[25]["local"], 2);
    }

    #[test]
    fn date_roundtrip() {
        for s in ["1998/01/02", "2024/02/29", "2026/12/26", "2027/01/01"] {
            assert_eq!(fmt_days(parse_date_days(s).unwrap()), s);
        }
        assert_eq!(parse_date_days(""), None);
        assert_eq!(parse_date_days("2026/13/01"), None);
    }

    #[test]
    fn ncdr_filter_heat_only() {
        let xml = "<feed><entry><title>高溫資訊</title><author><name>氣象署</name></author>\
<link rel=\"alternate\" href=\"https://example.invalid/a.cap\" /><summary type=\"html\">高溫</summary>\
<category term=\"高溫\" /><updated>2026-07-01T10:00:00+08:00</updated></entry>\
<entry><title>水庫放流</title><category term=\"水庫放流\" /></entry></feed>";
        let (total, heat, cats) = parse_ncdr_feed(xml);
        assert_eq!(total, 2);
        assert_eq!(heat.len(), 1);
        assert_eq!(heat[0]["category"], "高溫");
        assert_eq!(cats.len(), 2);
        let (t2, h2, _) = parse_ncdr_feed("<feed></feed>");
        assert_eq!((t2, h2.len()), (0, 0));
    }

    #[test]
    fn heat_collectors_defensive() {
        let v = json!({"records": {"location": [
            {"locationName": "Taipei", "hazardConditions": {"hazards": [
                {"info": {"phenomena": "heat", "significance": "warning"}}]}},
            {"locationName": "Nowhere"}
        ]}});
        let mut out = Vec::new();
        collect_heat_alerts(&v, &mut out);
        assert!(out.iter().any(|a| a["location"] == "Taipei"));
        let v2 = json!({"records": [{"HeatInjuryIndex": "38.5"}, {"other": 99}]});
        let mut vals = Vec::new();
        collect_heat_index(&v2, &mut vals);
        assert_eq!(vals, vec![38.5]);
    }

    #[test]
    fn rule_unknown_without_data() {
        let rule = Rule { id: "1".into(), county: "高雄市".into(), threshold: 3, created_at: 0 };
        let rows = parse_dengue_csv(SAMPLE);
        let today = parse_date_days("2026/12/26").unwrap();
        let cs = summarize_counties(&rows, today);
        assert_eq!(rule_state(&rule, &cs, false), "unknown");
        assert_eq!(rule_state(&rule, &cs, true), "not_triggered");
        let rule2 = Rule { threshold: 2, ..rule.clone() };
        assert_eq!(rule_state(&rule2, &cs, true), "triggered");
    }

    #[test]
    fn timeseries_catalog_daily_weekly_monthly_and_county() {
        let rows = parse_dengue_csv(SAMPLE);
        let defs = series_defs();
        assert_eq!(defs.len(), 75);
        let daily = defs.iter().find(|d| d.id == "national_daily_total").unwrap();
        let points = series_points(&rows, daily);
        assert_eq!(points.first().unwrap()["date"], "2025/06/01");
        assert_eq!(points.last().unwrap()["date"], "2026/12/21");
        assert_eq!(points.iter().map(|p| p["value"].as_i64().unwrap()).sum::<i64>(), 5);
        let stats = series_stats(&points, "daily");
        assert_eq!(stats["sum"], 5);
        assert_eq!(stats["max"], 2);

        let weekly = defs.iter().find(|d| d.id == "national_weekly_local").unwrap();
        let weekly_points = series_points(&rows, weekly);
        assert_eq!(weekly_points.len(), 52);
        assert_eq!(weekly_points.last().unwrap()["value"], 2);

        let county = defs
            .iter()
            .find(|d| d.id == "county_monthly_local:高雄市")
            .unwrap();
        let county_points = series_points(&rows, county);
        assert_eq!(county_points.len(), 12);
        assert_eq!(county_points.last().unwrap()["date"], "2026-12");
        assert_eq!(county_points.last().unwrap()["value"], 2);
        assert_eq!(county_points.last().unwrap()["period_end"], "2026/12/21");
        assert!(series_points(&[], daily).is_empty());
        assert_eq!(series_stats(&[], "daily")["trend"], "cannot_judge");
    }

    #[test]
    fn indicators_known_and_cannot_judge() {
        let rows = parse_dengue_csv(SAMPLE);
        let today = parse_date_days("2026/12/26").unwrap();
        let data = DengueData {
            status: "ok".into(),
            error: None,
            fetched_at: Some(1_000),
            rows,
        };
        let heat = json!({
            "status": "no_key", "judgement": "unknown",
            "heat_alerts": [], "max_heat_index": null
        });
        let ncdr = json!({
            "status": "ok", "judgement": "unknown", "heat_alerts": []
        });
        let v = build_indicators(&data, &heat, &ncdr, today, 1_060);
        assert_eq!(v["judgement"], "known");
        let by_id = |id: &str| {
            v["indicators"].as_array().unwrap().iter()
                .find(|i| i["id"] == id).unwrap().clone()
        };
        assert_eq!(by_id("total_cases_12m")["value"], 5.0);
        assert_eq!(by_id("local_30d")["value"], 2.0);
        assert_eq!(by_id("local_7d")["value"], 2.0);
        assert_eq!(by_id("local_7d_momentum_pct")["judgement"], "cannot_judge");
        assert_eq!(by_id("attention_distribution")["distribution"]["watch"], 1);
        assert_eq!(by_id("cwa_heat_alert_count")["judgement"], "cannot_judge");
        assert_eq!(by_id("ncdr_heat_alert_count")["judgement"], "cannot_judge");

        let failed = DengueData {
            status: "upstream_error".into(),
            error: Some("http_500".into()),
            fetched_at: Some(1_000),
            rows: Vec::new(),
        };
        let v2 = build_indicators(&failed, &heat, &ncdr, today, 1_060);
        assert_eq!(v2["judgement"], "cannot_judge");
        assert!(v2["indicators"].as_array().unwrap().iter()
            .find(|i| i["id"] == "total_cases_12m").unwrap()["value"].is_null());
    }

    #[test]
    fn csv_escape_quotes() {
        assert_eq!(csv_escape("a,b"), "\"a,b\"");
        assert_eq!(csv_escape("plain"), "plain");
        assert_eq!(split_csv_line("a,\"b,c\",d"), vec!["a", "b,c", "d"]);
    }
}
