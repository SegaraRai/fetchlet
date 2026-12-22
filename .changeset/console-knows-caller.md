---
"@fetchlet-crates/fetchlet": minor
---

**Breaking:** The callback of `HostServices::console` receives a `&ConsoleMessage` instead of a `ConsoleLevel` and a `&str`. `message.context()` is the trusted `Context` of the invocation that logged the message, such as its request ID. Replace `|level, message|` with `|message|`, and read `message.level()` and `message.text()`.
