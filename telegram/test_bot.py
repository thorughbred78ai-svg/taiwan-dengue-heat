#!/usr/bin/env python3
"""Unit tests for telegram/bot.py pure helpers. Run: python3 telegram/test_bot.py"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bot import crossed, format_dengue, format_heat  # noqa: E402


def main():
    assert crossed(2, 3, 3) is True
    assert crossed(3, 5, 3) is False      # already above: deduped
    assert crossed(None, 9, 3) is False   # unknown baseline never fires
    assert crossed(0, None, 3) is False   # unknown now never fires
    assert "無法判讀" in format_dengue({"status": "upstream_error"})
    assert "無法判讀" in format_heat({"status": "no_key"}, {"status": "upstream_error"})
    ok = {"status": "ok", "total_cases": 10, "local_cases": 4, "imported_cases": 6,
          "latest_onset": "2026/12/21",
          "counties": [{"county": "高雄市", "total": 5, "local": 4, "imported": 1,
                        "local_30d": 3, "attention": "elevated"}]}
    assert "高雄市" in format_dengue(ok, "高雄市")
    assert "1922" in format_dengue(ok)
    assert "不代表安全" in format_heat({"status": "no_key"},
                                      {"status": "ok", "heat_alerts": []})
    print("telegram bot tests OK")


if __name__ == "__main__":
    main()
