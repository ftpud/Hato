# Investigating plugin issues

A practical map of **where the truth lives** and **how to trace a symptom to a code path**.
Read [marketplace](marketplace.md), [lifecycle and permissions](lifecycle-and-permissions.md) and
[build and reload](build-and-reload.md) for the contracts; this file is for diagnosis.

## 1. Start with three questions

1. **Which profile?** Every install, approval and generation lives under one data dir. Two Hato
   instances on the same machine can disagree completely.
2. **Did it actually fail?** A silent UI is often a successful operation whose feedback was lost
   during a hot-swap. Check the audit log before touching any files.
3. **Which "version" is being discussed?** Marketplace version, local build number and kernel
   generation are three different counters (see §4).

## 2. Where state lives

`Config::data_dir` is `dirs::data_dir()/Hato` unless `--data-dir` is passed; with no OS data dir it
falls back to `<cwd>/.dev-data/Hato` (`kernel/src/config.rs:116-121`). macOS: `~/Library/Application
Support/Hato`. Linux: `~/.local/share/hato`. Windows: `%LOCALAPPDATA%\Hato`.

| Path under data dir | What it proves |
| --- | --- |
| `logs/kernel.log` | Slow ops, audit lines, redraw stats, activation/swap failures |
| `logs/modules.log` | `[id@generation] error/warn` — the **real** JS error text, often the only place it appears |
| `logs/audit.log` | One JSON object per line: `time`, `module`, `generation`, `op`, `detail`, `result`, `approver` |
| `plugins.json` | Enabled flags per installed module id (not versions) |
| `plugins/<id>/manifest.json` | The installed bytes' manifest: `version`, `pluginPackage`, capabilities, `calls` |
| `plugins/<id>/dist/<id>.mjs` | The code actually running |
| `artifacts/<id>/NNNN.mjs` | Saved local builds/generations; `NNNN` is a build number, not a release version |
| `module-registry.json` | Static manifest registry of discovered modules |
| `approved-grants.json`, `security/` | Persisted capability/permission approvals (never hand-edit) |
| `marketplace-downloads/<uuid>/` | Staged marketplace artifacts from the last install/update attempts |
| `sqlite/persistence.db`, table `settings` | Module settings, notably `plugins.receipts.v1` |

Repository facts:

| Path | Meaning |
| --- | --- |
| `plugins.lock.json` (host repo) | Pinned built-in module revisions, base URL, advertised versions |
| `Hato-plugins/plugins.catalogue.json` | Catalogue bundled into the settings module at build time (dev/offline offers) |
| `Hato-plugins/catalogue.json` | Published catalogue exported for a release; clients refetch from the branch SHA |
| `modules/ui/settings/src/marketplace.ts` | All marketplace version comparison, download, staging and install logic |
| `modules/ui/settings/src/index.ts` | Plugins-page UI state, action dispatch, status/busy rendering |
| `kernel/src/ops.rs` `plugins.*` | RPC dispatch and capability requirements |
| `kernel/src/kernel.rs` | `install_plugin`, `install_plugins`, `require_approval`, `finish_self_update`, `swap` |

## 3. Read the logs

```sh
D="$HOME/Library/Application Support/Hato"          # adjust per platform/profile

# Every approval or install attempt, with outcome and the requester generation
grep -E '"op":"plugins.install"' "$D/logs/audit.log" | tail -40

# Group successful installs by second to see distinct transactions
grep '"result":"ok"' "$D/logs/audit.log" | grep '"op":"plugins.install"' \
  | python3 -c 'import sys,json,collections; c=collections.Counter(json.loads(l)["time"][:19] for l in sys.stdin); [print(k,v) for k,v in sorted(c.items())]'

# Module-side errors (often the only useful error message)
grep -E '\[settings@|\[persistence@' "$D/logs/modules.log" | tail -40

# Audit for a specific operation
grep '"op":"modules.activate"' "$D/logs/audit.log" | tail -20
```

`result` values worth knowing: `auto-approved (allow)`, `approved`, `denied`, `expired`, `ok`,
`EACTIVATE`, `EROLLBACK`, `EDEPENDENTS`, `EBUSY` (see `kernel/src/approvals.rs:86`, `kernel.rs:1025`).

## 4. Three kinds of version — do not mix them

1. **Marketplace package version** (`0.1.73`, `0.1.22`): top-level `version` in a manifest, plus
   `pluginPackage` / `pluginType`. `Manifest.metadata` is `#[serde(flatten)]`
   (`kernel/src/grants.rs:38-84`), so `plugins.list()` reports these as
   `PluginInfo.metadata.version` (`kernel.rs:896-913`). This is what the marketplace compares.
2. **Local build number** (`settings@0096`): incrementing number in `artifacts/<id>/`. Comes from
   `modules_build`, dev-watch or an install; says nothing about marketplace versions.
3. **Generation id** (`generation: 52` in audit, `[settings@52]` in modules.log): one executing JS
   runtime. A generation is retired on every hot-swap. If an audit `generation` is no longer in
   `modules_describe` → `generations`, that code ran in a dead generation and its in-memory state
   is gone.

Marketplace version resolution in `marketplace.ts`:

- `packageVersion(p, plugins)` = all members' `metadata.version` (if equal) when they are a real
  installed copy (`source: user`, resolved `dir`) → `receipts[p.id]` → bundled catalogue version
  for builtin-only members.
- **Dev-watch trap:** with `--dev-watch`, `discover_all()` keeps the editable checkout's manifest
  (`source: builtin`, `dir: null`) instead of the installed marketplace copy
  (`kernel.rs:180-193`). `plugins.list()` then reports the *source* version, e.g. foundation
  `0.1.71` while the installed marketplace version is `0.1.73`. Comparing that stale number with
  the catalogue re-offers every published update forever ("Update all (6)") even though each click
  installs successfully. Always use the persisted receipt for those modules; this is why
  `packageVersion` only trusts metadata from a `source: user` member with a directory.
- receipts come from `plugins.receipts.v1` in persistence; loaded by `refreshMarket()` **and on
  `activate()`** (a settings swap resets all module globals).
- `isNewer(target, current)` requires two real `X.Y.Z` strings. An unknown installed version is
  **not** an update; callers that need "unknown means install" test `!current` explicitly.

## 5. Trace an update end to end

```
marketNodes() Update button            modules/ui/settings/src/marketplace.ts:200-208
  -> pluginAction("marketInstall"|"marketUpdateAll")   .../index.ts:343-375
  -> installPackage() / updateAllPackages()             .../marketplace.ts:234-243
  -> refreshMarket()  (GitHub commit SHA -> catalogue, merge, validate plans)
  -> installPackages()                                  .../marketplace.ts:244-333
       plan() dependency closure, hash-verify downloads, stage to marketplace-downloads/
  -> host.plugins.installMany(paths)   sdk/types.ts:256, kernel/src/js/prelude.js:267
  -> ops.rs:1118 -> kernel.rs:710 install_plugins()
       require_approval("plugins.install", "Install plugin updates?")
       -> install_plugin_inner() per module -> activate or defer self-update
       -> finish_self_update() if settings itself was updated (kernel.rs:788)
  -> swap(): fence -> snapshot(old) -> activate(new, prev) -> health -> cutover (kernel.rs:1118)
  -> receipts persisted, then managePackage("enable") for auto-enabled packages
```

**Silent-update trap:** `foundation` contains `settings`. When `Update all` replaces settings,
`finish_self_update()` waits for the RPC to become idle, then swaps the generation. The UI's
`pluginBusy` / `pluginStatus` live in module globals of the *old* generation, so the spinner simply
disappears and the "Installed …" message is never rendered. The fix carries `pluginStatus` through
`snapshot()` → `activate(prev)` with a short expiry. Always check the audit log before assuming
the update failed. A brief native toast ("settings updated live") may be the only other trace.

## 6. Approval flow

`require_approval()` (`kernel.rs:1025`) sends an `ApprovalsChanged` UI message and waits up to
**600 s**. `Decision::Automatic("allow")` or `Option("allow")` → proceed; deny/expire → `EDENIED`.
This profile auto-approves (`auto-approved (allow)`, `native-auto-approve`), so no dialog appears.
If an approval is pending, the action's `run()` wrapper stays busy until it resolves — this looks
like "it thinks forever". Check `approvals.snapshot()` / the UI, never `approved-grants.json`.

## 7. Symptom → first place to look

| Symptom | Likely cause | Check |
| --- | --- | --- |
| Update spins, then nothing, no error | settings self-update swapped the generation; status lost (or hidden native toast) | audit `plugins.install` results; installed manifest versions |
| Update count never drops | dev-watch reports checkout source versions instead of installed copies; stale receipts/catalogue after a swap | `plugins.list()` `source`/`dir`/`metadata.version` vs installed `plugins/<id>/manifest.json`; receipts key; `packageVersion` |
| "This plugin update needs the new Hato host" | `ctx.host.plugins.installMany` missing | rebuild/restart the host; `prelude.js:267` |
| "...has not been published" | local catalogue newer than published and no dev `sourceInfo` grant | `refreshMarket`, `plugins.catalogue.json` vs `catalogue.json` |
| "Integrity mismatch: <path>" | artifact hash differs from catalogue | refetch, republish prepared artifacts; never overwrite a published version |
| "Artifact metadata mismatch" | manifest id/version/pluginPackage disagree with catalogue | exported manifest vs catalogue entry |
| "Disable dependent plugins first" | package dependents check | `plugins.dependents`, other package `dependencies` ranges |
| "approval denied/expired" | dialog missed or rejected | audit `result`; 600 s timeout |
| "`<id>` is draining; shared-state mutation rejected" | a call from a retired generation after swap | generation in `modules_describe`, audit timing |
| "activation failed; previous version kept" | new bundle failed health/render check | `modules.log` `[id@gen] error`, audit `EACTIVATE` |
| Enabled but not active | approval pending, missing dependency, activation error | `plugins.list()` `pendingApprovals`, `lastError` |
| Marketplace list empty after Refresh | fetch failure or unavailable artifact; list must not be erased | `net.fetch` status in modules.log, `refreshMarket` |

## 8. Copy-paste recipes

```sh
D="$HOME/Library/Application Support/Hato"          # or ~/.local/share/hato

# Installed package versions (grouped by pluginPackage)
python3 - <<'PY'
import json, os, collections
root = os.path.expanduser('~/Library/Application Support/Hato/plugins')
by = collections.defaultdict(set)
for name in os.listdir(root):
    f = os.path.join(root, name, 'manifest.json')
    if os.path.isfile(f):
        d = json.load(open(f)); by[d.get('pluginPackage') or '(none)'].add((name, d.get('version')))
for pkg, members in sorted(by.items()): print(pkg, sorted(members))
PY

# Persisted receipts
python3 - <<'PY'
import sqlite3, os, json
db = os.path.expanduser('~/Library/Application Support/Hato/sqlite/persistence.db')
print(json.loads(sqlite3.connect(db).execute("select value_json from settings where key='plugins.receipts.v1'").fetchone()[0]))
PY

# Compare installed versions with the catalogue the app fetches (branch from bundled catalogue)
python3 - <<'PY'
import json, urllib.request
b = json.load(open('Hato-plugins/plugins.catalogue.json'))
branch = b.get('branch') or 'main'
sha = json.load(urllib.request.urlopen(f'https://api.github.com/repos/ftpud/Hato-plugins/commits/{branch}'))['sha']
c = json.load(urllib.request.urlopen(f'https://raw.githubusercontent.com/ftpud/Hato-plugins/{sha}/catalogue.json'))
print('revision', sha)
for p in sorted(c['packages'], key=lambda p: p['id']): print(p['id'], p['version'])
PY
```

In-app module tools (preferred over reading artifacts by hand):
`modules_describe({id})` — manifest, active build/generation, runtime paths, last build;
`modules_list()` — active labels and saved builds; `modules_logs({id})` — module log lines;
`modules_build({id})` → stage; `modules_activate({id, stageId})` → cutover; `modules_rollback({id})`.

## 9. Build vs activate

A plain `npm run build -- <module>` writes seed bundles only. The running app picks up changes
through `--dev-watch` or an explicit `modules_build` + `modules_activate` (both need native
approval). A successful bundle build is **not** activation; always report which of built, staged,
activated or restart-required actually happened. Never edit live installed manifests, approved
grants or protected cached artifacts to "repair" a state — use the normal update/reload/rollback
path, which keeps rollback artifacts.

## 10. Worked example: "5 updates available, Update does nothing"

Observed in this checkout on 2026-11-29:

- `audit.log` showed five `plugins.install` transactions over ~2 minutes, each with 30+ `ok`
  lines and `auto-approved (allow)`.
- Installed manifests moved `foundation 0.1.72 → 0.1.73`, `core-acp 0.1.27 → 0.1.28`,
  `agents 0.1.22 → 0.1.23`, `automation → 0.1.19`, `language-service → 0.1.20`, `remote → 0.1.11`.
- `audit generation 52` appeared repeatedly; `modules.log` showed `settings@0094` activated 93 ms
  after the last install — the requester generation had been retired.
- Conclusion: the update succeeded; the UI lost its result on the settings swap, and a fresh
  generation with empty module state kept reporting stale offers. Fixes: restore status via
  snapshot/activate, restore receipts on activation, and stop treating an unknown version as an
  update.
- In a `--dev-watch` launch the module-dev scan also rebuilds and re-activates local source builds
  right after a marketplace install (audit `modules.stage` / `modules.activate` from `module-dev`),
  so the installed artifact is immediately replaced by the checkout build. The receipt is the only
  durable record of which marketplace version was installed.
- The count still did not drop. With `--dev-watch`, `plugins.list()` reported the checkout's source
  versions (`foundation 0.1.71`, `agents 0.1.21`, …) while the installed marketplace manifests were
  `0.1.73` / `0.1.23`. Replaying those numbers through `availableUpdates()` reproduced six offers —
  exactly the phantom "updates". `git` was never in the batch because the source manifest already
  said `0.1.22` while the installed copy was `0.1.19`. Fix: only trust `metadata.version` from
  `source: user` members with a resolved `dir`; otherwise use the persisted receipt.
