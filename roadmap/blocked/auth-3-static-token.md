---
id: auth-3
title: static long-lived token support
topic: auth
status: blocked
blocked_by: [auth-2]
---

Support pre-provisioned long-lived API tokens (`CentreonAuth::StaticToken`):
skip login entirely, and surface 401/403 as `Error::AuthTokenRejected`
instead of attempting a re-login.
