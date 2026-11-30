# Cloud remote control: host boundary

Phase 1 lets a browser prove possession of a host-approved X25519 key and use a small Rust
allowlist over the existing encrypted relay channel. Cloud approval, registration or device lists
never authorize a host by themselves.

## Device state and commands

The daemon owns `<daemon-home>/cloud/browser-devices.json` (private, atomically replaced). It stores
approved keys, short-lived pending approval codes, revoked-key tombstones and the default-on
`allowApprovalsFromWeb` setting. Approval and audit metadata are under `<daemon-home>/data/logs/`:

```text
hato cloud devices list [--dir DIR]
hato cloud devices approve ABCD-EFGH [--dir DIR]
hato cloud devices revoke <PUBLIC-KEY-OR-FINGERPRINT> [--dir DIR]
hato cloud devices approvals on|off [--dir DIR]
```

`cloud.browser.approve` only accepts an unexpired pending entry with the matching code and key. A
desktop can approve over its existing encrypted control channel; if the code is not already pending,
the host resolves it through the enrolled host credential at
`GET /enrol/host/browser-device?code=...` and stages the returned `{publicKey, name}` before approval.
CLI approval uses the same resolve-and-stage path. The expected Cloud response is
`{ "publicKey": "<64 hex>", "name": "..." }`; Cloud can name a key but cannot approve it. The host
records the authenticated desktop fingerprint (or `cli`) as the approval actor.

The `cloud` service can call `cloud.browser.list`, `cloud.browser.revoke`, `cloud.browser.audit` and
`cloud.browser.setting` through `daemon.request`; these operations require `remote.daemon.admin`.
`cloud.browser.setting` with `{}` reads the current value; `{allowApprovalsFromWeb: boolean}` sets it.
Revocation closes matching live browser channels and future handshakes fail, including when a key
was previously seen in a desktop authorization cache.

## Browser channel

Noise parameters are unchanged:

- `Noise_IK_25519_ChaChaPoly_BLAKE2s`
- prologue: UTF-8 `Hato Cloud relay v1`
- empty handshake payloads; browser is initiator, host is responder
- one complete Noise message per relay `DATA` frame (no extra length prefix)
- Hato plaintext records have a one-byte prefix: `1` followed by at most 16,367 data bytes, or `0`
  for EOF

A browser may open only `Control` channels. It keeps one channel per host open and sends
newline-delimited JSON requests over it; the host answers each in order with one line and keeps the
channel open until the browser sends EOF, a request cannot be framed (oversized or no newline), or
the key is revoked. Requests are always `1`-prefixed data records; a lone `0` record ends the channel:

```json
{"id":"request-id","method":"sessions.list","params":{}}
```

The response is one newline-delimited JSON value:

```json
{"id":"request-id","ok":true,"result":{}}
```

```json
{"id":"request-id","ok":false,"error":{"code":"EREQUEST","message":"request method is not allowed"}}
```

Allowed methods:

- `host.info`
- `sessions.list`, `sessions.view`, `sessions.prompt`, `sessions.cancel`, `sessions.permission`
- `runs.list`, `runs.view`, `runs.cancel`, `runs.answer`, `runs.send`, `runs.blockAction`,
  `runs.blockOutput`

`sessions.permission` accepts `{id, permissionId, optionId}` or `{id, permissionId, allow}` and is
refused while `allowApprovalsFromWeb` is off. Terminals, files, Git, modules, settings, policy,
autopilot, device management and starting agents/workflows are not exposed.

Limits are 64 KiB per request, 1 MiB per response, 60 requests per minute per device with a burst of
10, at most four requests in flight per device across its channels, and a 10-second timeout per request (an idle
channel has no timeout). A rate-limited request gets an error reply and the channel stays open. Responses larger
than one relay record are chunked using the normal Hato transport records.

## Daemon contract and audit

The connector calls daemon op `cloud.control` with:

```json
{"method":"sessions.list","params":{},"publicKey":"<authenticated key>","deviceFingerprint":"<sha256>"}
```

The daemon rechecks approval and the web-approval setting, then invokes the `cloud-control` module
method of the same name with `meta.caller = "cloud.browser"` and
`args = {...params, deviceFingerprint}`. `host.info` is assembled by Rust and does not call the
module.

`data/logs/cloud-browser-audit.jsonl` records timestamp, device fingerprint, method and outcome.
Management records may include the approval actor. Request params, prompts, transcripts, tool
arguments, module results and approval codes are never written to the audit log.
