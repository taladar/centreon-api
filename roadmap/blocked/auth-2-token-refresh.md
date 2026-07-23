---
id: auth-2
title: lazy ensure_token + 401/403 re-login-retry-once
topic: auth
status: blocked
blocked_by: [auth-1]
---

`ensure_token()` in the request choke point: lazily log in when the cache is
empty and auth is `Credentials`; attach `X-AUTH-TOKEN`; on 401/403 invalidate
the cache, re-login and retry the request exactly once (Centreon session
tokens idle-expire after about an hour).
