# Telegram 範例 / Telegram example

查詢與門檻推播範例，未預先連接 Telegram；以自己的 BotFather token 啟動驗證。
Query/push example, not pre-connected; run with your own BotFather token.

```bash
export TELEGRAM_BOT_TOKEN=your_bot_token_here
export TELEGRAM_ALLOWED_CHAT_IDS=123456  # whitelist; unauthorized only /id
python3 telegram/bot.py --dry-run        # test against local API
python3 telegram/bot.py
python3 telegram/test_bot.py             # unit tests
```

指令 / Commands: `/dengue [縣市]` `/heat` `/subscribe <縣市> <門檻>` `/id`
訂閱推播：縣市近 30 日本土病例向上跨越門檻時通知，去重、訂閱時建立基準
不補送舊狀態；抓取失敗為無法判讀，不推播為安全也不誤報警示。非醫療建議。
Push: notify on upward threshold crossing of county local cases (last 30
days), deduped, baseline at subscribe; unknown data never pushes as safe or
as an alert. Not medical advice.
