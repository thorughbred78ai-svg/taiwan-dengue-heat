#!/bin/sh
# taiwan-dengue-heat API examples (service on 127.0.0.1:8935)
set -eu
curl -s http://127.0.0.1:8935/healthz; echo
curl -s http://127.0.0.1:8935/api/dengue | head -c 600; echo
curl -s http://127.0.0.1:8935/api/trend | head -c 400; echo
curl -s http://127.0.0.1:8935/api/timeseries | head -c 400; echo
curl -s "http://127.0.0.1:8935/api/timeseries?series=national_weekly_local" | head -c 400; echo
curl -s "http://127.0.0.1:8935/api/timeseries.csv?series=national_weekly_local" | head -5
curl -s http://127.0.0.1:8935/api/indicators | head -c 600; echo
curl -s http://127.0.0.1:8935/api/heat; echo
curl -s http://127.0.0.1:8935/api/ncdr | head -c 400; echo
curl -s http://127.0.0.1:8935/api/guidance | head -c 400; echo
curl -s "http://127.0.0.1:8935/api/export.csv" | head -5
