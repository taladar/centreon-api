---
id: query-3
title: AllPages iterator + AllPagesAsync stream
topic: query
status: blocked
blocked_by: [query-1]
---

Port redmine-api's `AllPages` iterator and `AllPagesAsync` stream (plus
`json_response_body_all_pages_stream`) to the page-based Centreon
pagination, so large result sets can be consumed lazily.
