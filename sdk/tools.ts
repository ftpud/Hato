// External programs Hato needs on a machine (Settings → Tool check). Plugins declare theirs in
// `manifest.json` → `contributes.tools`; agent providers and language servers are derived from
// their own contributions. Data only: a manifest names packages, never a command line, so the
// install command the user runs is always built here.
import type { PluginInfo } from "./types";
import { agentProviders } from "./agent-providers";
import { languageDefinitions } from "./languages";
import { sha256Hex } from "./sha256";

export type PackageManager = "brew" | "apt" | "dnf" | "pacman" | "apk" | "zypper" | "winget";
/** One entry of `contributes.tools`. */
export interface ToolRequirement {
  id: string;
  name: string;
  /** What stops working without it, in a few words. */
  purpose: string;
  /** Program names on PATH or absolute/`~/` paths; the first one present counts. */
  commands: string[];
  /** Argument that prints the version. The program is only run when this is set. */
  version?: string;
  minMajor?: number;
  optional?: boolean;
  packages?: Partial<Record<PackageManager, string>>;
  /** npm packages, space separated. */
  npm?: string;
  url?: string;
}
export type ToolGroup = "Core tools" | "AI agents" | "Language servers" | "MCP servers" | "Folders and files";
export interface ToolCheck extends ToolRequirement { group: ToolGroup; kind: "command" | "path"; /** Settings section that installs it. */ setup?: { module: string; section: string } }
export type ToolStatus = "ok" | "missing" | "outdated" | "broken";
export interface ToolResult {
  id: string; name: string; purpose: string; group: ToolGroup; optional: boolean; status: ToolStatus;
  path: string | null; version: string | null; detail: string | null;
  command: string | null; url: string | null; setup: { module: string; section: string } | null;
}
export interface ToolMachine {
  id: string; name: string; workspaceId: string; busy: boolean; error: string | null; checkedAt: number | null;
  os: "macos" | "linux" | "windows" | null; results: ToolResult[];
}
/** State published as `projects.tools`. */
export interface ToolReport { selected: string | null; machines: ToolMachine[] }

const str = (v: unknown, max: number): v is string => typeof v === "string" && v.length > 0 && v.length <= max && !/[\r\n\t\0]/.test(v);
// No shell metacharacters: these strings become part of a command line. `~`/`^` are npm ranges, kept out.
const PACKAGES = /^[A-Za-z0-9@][A-Za-z0-9@._+\/-]*( [A-Za-z0-9@-][A-Za-z0-9@._+\/-]*)*$|^--cask [A-Za-z0-9._-]+$/;
const MANAGERS: PackageManager[] = ["brew", "apt", "dnf", "pacman", "apk", "zypper", "winget"];

export function parseTool(raw: any): ToolRequirement | null {
  if (!raw || typeof raw !== "object" || !str(raw.id, 48) || !/^[a-z0-9][a-z0-9._-]*$/.test(raw.id) || !str(raw.name, 80) || !str(raw.purpose, 200)) return null;
  if (!Array.isArray(raw.commands) || !raw.commands.length || raw.commands.length > 20 || !raw.commands.every((c: unknown) => str(c, 200) && !(c as string).startsWith("-"))) return null;
  const packages: ToolRequirement["packages"] = {};
  for (const m of MANAGERS) if (str(raw.packages?.[m], 200) && PACKAGES.test(raw.packages[m])) packages[m] = raw.packages[m];
  return { id: raw.id, name: raw.name, purpose: raw.purpose, commands: [...raw.commands], packages, optional: raw.optional === true,
    ...(raw.version === "--version" || raw.version === "-version" || raw.version === "version" ? { version: raw.version } : {}),
    ...(Number.isInteger(raw.minMajor) && raw.minMajor > 0 ? { minMajor: raw.minMajor } : {}),
    ...(str(raw.npm, 200) && PACKAGES.test(raw.npm) ? { npm: raw.npm } : {}),
    ...(str(raw.url, 300) && /^https:\/\//.test(raw.url) ? { url: raw.url } : {}) };
}

/** Everything enabled plugins need. The first plugin to declare an id wins. */
export function toolChecks(plugins: PluginInfo[]): ToolCheck[] {
  const out: ToolCheck[] = [], seen = new Set<string>();
  const add = (t: ToolCheck) => { if (!seen.has(t.id)) { seen.add(t.id); out.push(t); } };
  for (const plugin of plugins) {
    if (!plugin.enabled || !Array.isArray(plugin.contributes?.tools)) continue;
    for (const raw of plugin.contributes.tools) { const t = parseTool(raw); if (t) add({ ...t, group: "Core tools", kind: "command" }); }
  }
  for (const p of agentProviders(plugins)) add({ id: `agent.${p.id}`, name: p.name, purpose: `Chats and agents with ${p.name}`, group: "AI agents", kind: "command",
    commands: [p.profile.executable], npm: `${p.adapter.pkg}@latest` });
  for (const { server, name } of languageDefinitions(plugins)) if (server) add({ id: `language.${server.id}`, name: server.id, purpose: `${name} code completion, errors and navigation`,
    group: "Language servers", kind: "command", commands: [server.executable], optional: true,
    ...(server.dependencySetup?.kind === "npm" && PACKAGES.test(server.dependencySetup.packages.join(" ")) ? { npm: server.dependencySetup.packages.join(" ") }
      : { setup: { module: "language-service", section: server.id } }) });
  return out;
}
/** A program named by the user's own configuration (agent profile, MCP server). */
export const customTool = (group: ToolGroup, name: string, command: string): ToolCheck =>
  ({ id: `custom.${sha256Hex(`${group}\0${name}\0${command}`).slice(0, 12)}`, name, purpose: `Runs ${command}`, group, kind: "command", commands: [command] });
export const pathCheck = (name: string, purpose: string, path: string): ToolCheck =>
  ({ id: `path.${sha256Hex(path).slice(0, 12)}`, name, purpose, group: "Folders and files", kind: "path", commands: [path] });

// ---- probe ---------------------------------------------------------------------------------------
const MARK = "__HATO_TOOL__", TAB = "\t";
/** `HATO_TOOLS`: one `id, kind, value, version argument` line per candidate. */
export const probeInput = (checks: ToolCheck[]) => checks.flatMap(c => c.commands.filter(v => !/[\r\n\t]/.test(v)).map(v => [c.id, c.kind, v, c.version || "-"].join(TAB))).join("\n");

// Agents are found through the login and the interactive shell (version managers such as nvm are
// often set up only in the latter), so both PATHs count.
export const TOOLS_POSIX = [
  `m=${MARK}; t=$(printf '\\t')`,
  "np=",
  "for mode in -lc -ic; do",
  `  q=$("\${SHELL:-/bin/sh}" "$mode" "exec /bin/sh -c 'printf \\"\\\\n__HATO_PATH__=%s\\\\n\\" \\"\\$PATH\\"'" </dev/null 2>/dev/null | sed -n 's/^__HATO_PATH__=//p' | tail -n 1)`,
  '  if [ -n "$q" ]; then np="$np$q:"; fi',
  "done",
  'PATH="$np$PATH"; export PATH',
  'os=$(uname -s); wsl=; if grep -qi microsoft /proc/sys/kernel/osrelease 2>/dev/null; then wsl=1; fi',
  `printf '%s\\tos\\t%s\\n' "$m" "$os"; printf '%s\\tuid\\t%s\\n' "$m" "$(id -u)"`,
  `for p in brew apt-get dnf pacman apk zypper; do if command -v "$p" >/dev/null 2>&1; then printf '%s\\tpm\\t%s\\n' "$m" "$p"; break; fi; done`,
  `if g=$(npm prefix -g 2>/dev/null </dev/null) && [ -n "$g" ]; then d="$g/lib/node_modules"; if [ -w "$d" ] || { [ ! -e "$d" ] && [ -w "$g" ]; }; then :; else printf '%s\\tnpmuser\\t1\\n' "$m"; fi; fi`,
  `printf '%s\\n' "$HATO_TOOLS" | while IFS="$t" read -r id kind value arg; do`,
  '  [ -n "$value" ] || continue',
  '  case "$value" in "~/"*) value="$HOME/${value#??}";; esac',
  `  if [ "$kind" = path ]; then if [ -e "$value" ]; then printf '%s\\tfound\\t%s\\t0\\t%s\\t\\n' "$m" "$id" "$value"; fi; continue; fi`,
  '  case "$value" in',
  '    */*) [ -x "$value" ] && [ ! -d "$value" ] || continue; p="$value";;',
  '    *) p=$(command -v -- "$value" 2>/dev/null) || continue; case "$p" in /*) ;; *) continue;; esac',
  '       case "$wsl:$p" in 1:/mnt/[a-z]/*) continue;; esac;;',
  "  esac",
  // Apple's /usr/bin placeholders open an installer dialog when run without the developer tools.
  '  case "$os:$p" in Darwin:/usr/bin/git|Darwin:/usr/bin/python3) xcode-select -p >/dev/null 2>&1 || continue;; esac',
  "  v=; c=0",
  '  if [ "$arg" != - ]; then v=$("$p" "$arg" 2>&1 </dev/null); c=$?; v=$(printf "%s\\n" "$v" | head -n 1 | tr "\\t" " "); fi',
  `  printf '%s\\tfound\\t%s\\t%s\\t%s\\t%s\\n' "$m" "$id" "$c" "$p" "$v"`,
  "done",
].join("\n");

export const TOOLS_WINDOWS = [
  "$ErrorActionPreference='SilentlyContinue'", `$m='${MARK}'`,
  "$env:Path=((@([Environment]::GetEnvironmentVariable('Path','Machine'),[Environment]::GetEnvironmentVariable('Path','User'))|Where-Object {$_}) -join ';')",
  "\"$m`tos`tWindows\"", "if (Get-Command winget -CommandType Application) { \"$m`tpm`twinget\" }",
  "foreach ($line in (\"$env:HATO_TOOLS\" -split \"`n\")) {",
  "  $a=$line -split \"`t\"; if ($a.Count -lt 4) { continue }; $id=$a[0];$value=$a[2];$p=$null",
  "  if ($value.StartsWith('~/')) { $value=Join-Path $env:USERPROFILE $value.Substring(2) }",
  "  if ($a[1] -eq 'path') { if (Test-Path -LiteralPath $value) { \"$m`tfound`t$id`t0`t$value`t\" }; continue }",
  "  if ([IO.Path]::IsPathRooted($value)) { if (Test-Path -LiteralPath $value -PathType Leaf) { $p=$value } }",
  "  else { $c=Get-Command -Name $value -CommandType Application | Select-Object -First 1; if ($c) { $p=$c.Source } }",
  // Store placeholders (python3.exe) are not installed programs.
  "  if (-not $p -or $p -like '*\\Microsoft\\WindowsApps\\python*') { continue }",
  // Collect all output before taking the first line: `Select-Object -First 1` ends the program early
  // (exit code -1). `Continue` keeps versions printed to stderr (java), which are otherwise dropped.
  "  $v='';$x=0; if ($a[3] -ne '-') { $global:LASTEXITCODE=0; $v=@(& { $ErrorActionPreference='Continue'; & $p $a[3] 2>&1 })[0]; $x=$LASTEXITCODE; $v=\"$v\".Replace(\"`t\",' ') }",
  "  \"$m`tfound`t$id`t$x`t$p`t$v\"",
  "}",
].join("\n");

export interface ToolProbe { os: ToolMachine["os"]; pm: PackageManager | null; root: boolean; npmUser: boolean; found: Map<string, { path: string; version: string; code: number }> }
export function parseToolProbe(stdout: string): ToolProbe {
  const r: ToolProbe = { os: null, pm: null, root: false, npmUser: false, found: new Map() };
  for (const line of stdout.split(/\r?\n/)) {
    const [mark, key, ...rest] = line.split(TAB);
    if (mark !== MARK) continue;
    if (key === "os") r.os = rest[0] === "Darwin" ? "macos" : rest[0] === "Linux" ? "linux" : rest[0] === "Windows" ? "windows" : null;
    else if (key === "uid") r.root = rest[0] === "0";
    else if (key === "pm") r.pm = rest[0] === "apt-get" ? "apt" : MANAGERS.find(m => m === rest[0]) || null;
    else if (key === "npmuser") r.npmUser = true;
    else if (key === "found") {
      const [id, code, path, version] = rest, hit = { path, version: version || "", code: Number(code) || 0 }, old = r.found.get(id);
      if (!old || (old.code !== 0 && hit.code === 0)) r.found.set(id, hit);
    }
  }
  if (!r.os) throw new Error("The tool check got no answer from this machine");
  return r;
}

/** The install command for this machine, or null when there is none to offer. */
export function installCommand(t: ToolRequirement, p: Pick<ToolProbe, "pm" | "root" | "npmUser" | "os">): string | null {
  // Never needs root: a global folder the user cannot write to is replaced by ~/.local.
  if (t.npm) return `npm install -g ${p.npmUser && p.os !== "windows" ? '--prefix "$HOME/.local" ' : ""}${t.npm}`;
  const name = p.pm && t.packages?.[p.pm];
  if (!name) return null;
  const sudo = p.root ? "" : "sudo ";
  switch (p.pm) {
    case "brew": return `brew install ${name}`;
    case "apt": return `${sudo}apt-get update && ${sudo}apt-get install -y ${name}`;
    case "dnf": return `${sudo}dnf install -y ${name}`;
    case "pacman": return `${sudo}pacman -S --needed --noconfirm ${name}`;
    case "apk": return `${sudo}apk add ${name}`;
    case "zypper": return `${sudo}zypper --non-interactive install ${name}`;
    case "winget": return `winget install --exact --id ${name}`;
    default: return null;
  }
}
const versionOf = (text: string) => /\d+(?:\.\d+)*/.exec(text.replace(/"1\.(\d)/, '"$1'))?.[0] || null;

export function evaluateTools(checks: ToolCheck[], probe: ToolProbe): ToolResult[] {
  return checks.map(c => {
    const hit = probe.found.get(c.id), version = hit && c.version && hit.code === 0 ? versionOf(hit.version) : null;
    const status: ToolStatus = !hit ? "missing" : hit.code !== 0 ? "broken" : c.minMajor && version && parseInt(version) < c.minMajor ? "outdated" : "ok";
    return { id: c.id, name: c.name, purpose: c.purpose, group: c.group, optional: !!c.optional, status, path: hit?.path ?? null, version,
      detail: status === "outdated" ? `Version ${c.minMajor} or newer is needed` : status === "broken" ? `Found, but it fails to run: ${hit!.version.slice(0, 160)}`
        : status === "missing" && c.kind === "path" ? c.commands[0] : null,
      command: c.kind === "path" ? null : installCommand(c, probe), url: c.url || null, setup: c.setup || null };
  });
}
