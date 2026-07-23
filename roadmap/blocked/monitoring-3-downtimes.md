---
id: monitoring-3
title: downtimes (list + create + delete)
topic: monitoring
status: blocked
blocked_by: [monitoring-1]
---

List downtimes (pageable), schedule host/service downtimes, and
`DELETE /monitoring/downtimes/{downtime_id}`. Writes return 204/empty
(`ignore_response_body`).
