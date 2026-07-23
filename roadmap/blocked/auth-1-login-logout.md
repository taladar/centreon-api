---
id: auth-1
title: login/logout types + explicit login()/logout(), token storage
topic: auth
status: blocked
blocked_by: [core-5]
---

`POST /login` request/response types (`security.credentials` body,
`security.token` response), explicit `login()` / `logout()` client methods
and the shared token cache (`Arc<RwLock<Option<String>>>`, std `RwLock`,
never held across an await).
