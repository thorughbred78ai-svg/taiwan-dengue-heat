#!/usr/bin/env python3
"""Telegram example for taiwan-dengue-heat (not pre-connected).

Creator: HHHuang. License: MIT.

Query dengue county summary via the local service and push when a subscribed
county's local cases in the last 30 days cross a threshold. Token comes from
the environment only; never commit it or paste it into chat.

  export TELEGRAM_BOT_TOKEN=your_bot_token_here
  export TELEGRAM_ALLOWED_CHAT_IDS=123456  # whitelist; unauthorized only /id
  python3 telegram/bot.py --dry-run        # test against local API, no Telegram
  python3 telegram/bot.py

Commands: /dengue [county] /heat /subscribe <county> <threshold> /id
Push: notify when a subscribed county's local-30d count crosses the threshold
upward, deduped; baseline is set at subscribe time (no backfill).
Unknown (fetch failure / no key) is reported as unknown, never as safe.
Not medical advice; suspected symptoms: seek care, hotline 1922.
"""
import json
import os
import sys
import time
import urllib.request

API = os.environ.get("DENGUE_HEAT_API", "http://127.0.0.1:8935")
STATE_PATH = os.path.join(os.path.dirname(os.path.abspath(__file__)), ".state.json")


def fetch_json(path):
    with urllib.request.urlopen(API + path, timeout=20) as r:
        return json.load(r)


def format_dengue(data, county=None):
    if data.get("status") != "ok":
        return "無法判讀（資料抓取失敗），不代表無疫情或安全。"
    rows = data.get("counties", [])
    if county:
        rows = [c for c in rows if c["county"] == county]
        if not rows:
            return f"找不到縣市：{county}（無法判讀）"
    lines = [
        f"登革熱縣市彙總（近12月 {data.get('total_cases')} 例，"
        f"本土 {data.get('local_cases')}／境外 {data.get('imported_cases')}；"
        f"最新發病日 {data.get('latest_onset') or '未知'}）"
    ]
    for c in rows[:22]:
        if c["total"] == 0 and not county:
            continue
        lines.append(
            f"{c['county']}: 總計 {c['total']}（本土 {c['local']}／境外 {c['imported']}），"
            f"近30日本土 {c['local_30d']}（{c['attention']}）"
        )
    lines.append("非醫療建議；疑似症狀請就醫，防疫專線 1922。無紀錄不代表無風險。")
    return "\n".join(lines)


def format_heat(heat, ncdr):
    lines = []
    if heat.get("status") == "ok" and heat.get("heat_alerts"):
        lines.append(f"CWA 高溫特報 {len(heat['heat_alerts'])} 項")
    else:
        lines.append("CWA 高溫：無法判讀（無金鑰、抓取失敗或未解析到特報），不代表無高溫風險。")
    if ncdr.get("status") == "ok":
        n = len(ncdr.get("heat_alerts", []))
        lines.append(f"NCDR 高溫類警報：{n} 項" if n else "NCDR 目前無高溫類警報項目（不代表安全）。")
    else:
        lines.append("NCDR 警報：無法判讀（抓取失敗），不代表無警報或安全。")
    return "\n".join(lines)


def crossed(prev, now, threshold):
    """True only on an upward crossing; unknown on either side never fires."""
    if prev is None or now is None:
        return False
    return prev < threshold <= now


def load_state():
    try:
        with open(STATE_PATH, encoding="utf-8") as f:
            return json.load(f)
    except (OSError, ValueError):
        return {"subs": {}, "last": {}}


def save_state(state):
    with open(STATE_PATH, "w", encoding="utf-8") as f:
        json.dump(state, f, ensure_ascii=False)


def tg(token, method, payload):
    req = urllib.request.Request(
        f"https://api.telegram.org/bot{token}/{method}",
        data=json.dumps(payload).encode(),
        headers={"Content-Type": "application/json"},
    )
    with urllib.request.urlopen(req, timeout=30) as r:
        return json.load(r)


def main():
    if "--dry-run" in sys.argv:
        print(format_dengue(fetch_json("/api/dengue")))
        print(format_heat(fetch_json("/api/heat"), fetch_json("/api/ncdr")))
        return
    token = os.environ.get("TELEGRAM_BOT_TOKEN", "")
    allowed = {x.strip() for x in os.environ.get("TELEGRAM_ALLOWED_CHAT_IDS", "").split(",") if x.strip()}
    if not token:
        sys.exit("TELEGRAM_BOT_TOKEN not set (env only, never commit)")
    state = load_state()
    offset = 0
    last_check = 0
    while True:
        try:
            updates = tg(token, "getUpdates", {"offset": offset, "timeout": 25}).get("result", [])
        except Exception as e:  # keep polling; never log the token
            print(f"getUpdates failed: {type(e).__name__}", file=sys.stderr)
            time.sleep(5)
            continue
        for u in updates:
            offset = u["update_id"] + 1
            msg = u.get("message") or {}
            chat_id = str((msg.get("chat") or {}).get("id", ""))
            text = (msg.get("text") or "").strip()
            if text == "/id":
                tg(token, "sendMessage", {"chat_id": chat_id, "text": f"chat id: {chat_id}"})
                continue
            if chat_id not in allowed:
                continue
            parts = text.split()
            reply = None
            if parts[:1] == ["/dengue"]:
                reply = format_dengue(fetch_json("/api/dengue"), parts[1] if len(parts) > 1 else None)
            elif parts[:1] == ["/heat"]:
                reply = format_heat(fetch_json("/api/heat"), fetch_json("/api/ncdr"))
            elif parts[:1] == ["/subscribe"] and len(parts) == 3 and parts[2].isdigit():
                county, threshold = parts[1], int(parts[2])
                state["subs"].setdefault(chat_id, []).append(
                    {"county": county, "threshold": threshold})
                # baseline at subscribe: record current value, no backfill push
                data = fetch_json("/api/dengue")
                cur = next((c["local_30d"] for c in data.get("counties", [])
                            if c["county"] == county), None) if data.get("status") == "ok" else None
                state["last"][f"{chat_id}:{county}:{threshold}"] = cur
                save_state(state)
                reply = f"已訂閱 {county} 近30日本土病例 >= {threshold}（基準已建立，不補送舊狀態）"
            if reply:
                tg(token, "sendMessage", {"chat_id": chat_id, "text": reply})
        if time.time() - last_check >= 3600 and state["subs"]:
            last_check = time.time()
            try:
                data = fetch_json("/api/dengue")
            except Exception:
                continue
            if data.get("status") != "ok":
                continue  # unknown never pushes as safe or as alert
            by_county = {c["county"]: c["local_30d"] for c in data.get("counties", [])}
            for chat_id, subs in state["subs"].items():
                for s in subs:
                    key = f"{chat_id}:{s['county']}:{s['threshold']}"
                    now = by_county.get(s["county"])
                    if crossed(state["last"].get(key), now, s["threshold"]):
                        tg(token, "sendMessage", {
                            "chat_id": chat_id,
                            "text": f"登革熱提醒：{s['county']} 近30日本土病例 {now}"
                                    f" 已達門檻 {s['threshold']}。落實巡倒清刷，"
                                    f"疑似症狀請就醫（1922）。",
                        })
                    if now is not None:
                        state["last"][key] = now
            save_state(state)


if __name__ == "__main__":
    main()
