// Visual workflows: shared definition contract, validation, prompt rendering and the
// self-configuration reference. Bundled into the daemon runtime (workflow-runner), the desktop
// gateway (workflows) and the designer (workflows-panel). Definitions use the same JSON shape
// as VibeEditor/HatoPad workflows, so existing definitions import unchanged where the block
// types are supported here.
import type { ChatMessage, PluginInfo } from "./types";
import type { AgentMcp, AgentProfile } from "./persistent-agents";

/** Bumped whenever the daemon runtime changes behavior; the gateway pushes a newer runtime when idle. */
export const WORKFLOW_RUNNER_VERSION = "15";

export type WorkflowBlockType =
  | "start_button" | "start_input" | "ai" | "chatbox" | "skill" | "mcp" | "task_controls" | "terminal_control"
  | "meeting" | "text" | "timer" | "user_prompt" | "yes_no_prompt" | "markdown" | "script" | "run_app" | "browser"
  | "http_trigger" | "socket_trigger" | "file_trigger" | "text_input";

/** A block type contributed by a plugin: always `<pluginId>.<name>`. */
export type PluginBlockType = `${string}.${string}`;

export type WorkflowAppAction = "start" | "status" | "kill" | "tail";
export type WorkflowTriggerAction = "status" | "configure" | "arm" | "disarm" | "wait" | "fetch";

export interface WorkflowTriggerConfig {
  /** http_trigger, socket_trigger (tcp): loopback TCP port (1024–65535, or 0 for an automatic free port). */
  port?: number;
  /** http_trigger: request path (default "/"). socket_trigger (unix) or file_trigger: workspace-relative path. */
  path?: string;
  /** http_trigger: HTTP method filter ("ANY", "GET", "POST", "PUT", "PATCH", "DELETE"; default "ANY"). */
  method?: string;
  /** http_trigger: HTTP response status code returned to the client (default 200). */
  statusCode?: number;
  /** http_trigger, socket_trigger: response body or acknowledgment reply sent to the client. */
  responseBody?: string;
  /** http_trigger: shared secret checked against Authorization (Bearer) or X-Hato-Token header. */
  secret?: string;
  /** socket_trigger: "tcp" (loopback TCP, default) or "unix" (Unix domain socket). */
  protocol?: "tcp" | "unix";
  /** socket_trigger, file_trigger: "line" (newline-delimited), "message" (each chunk/edit) or "eof" (on close). */
  framing?: "line" | "message" | "eof";
  /** file_trigger: "auto" (detect file or FIFO pipe), "file" (regular file) or "pipe" (named pipe / FIFO). */
  mode?: "auto" | "file" | "pipe";
  /** file_trigger: create the file or FIFO pipe on workflow start when missing. */
  createIfMissing?: boolean;
  /** Keep the trigger armed after firing (otherwise it disarms after maxEvents, default 1). */
  continuous?: boolean;
  /** Maximum trigger events before disarming (when continuous is not set). */
  maxEvents?: number;
}

export interface WorkflowDataSchema {
  type: "string" | "number" | "boolean" | "object" | "array";
  properties?: Record<string, WorkflowDataSchema>; required?: string[]; items?: WorkflowDataSchema;
}

export interface WorkflowBlock {
  id: string;
  type: WorkflowBlockType | PluginBlockType;
  label: string;
  description?: string;
  /** Prompt template, text content, question or instructions depending on the type. */
  prompt: string;
  position: { x: number; y: number };
  /** script, run_app */ command?: string;
  /** script */ timeoutSeconds?: number;
  /** timer */ seconds?: number;
  /** run_app */ app?: { name: string; actions?: WorkflowAppAction[]; action?: WorkflowAppAction; lines?: number };
  /** ai, chatbox: an ACP provider profile id (Settings → AI providers). Empty uses the run default. */ profileId?: string;
  /** ai, chatbox: HatoPad provider name (claude, codex, …); used when no profileId is set. */ provider?: string;
  /** ai, chatbox */ model?: string;
  /** ACP thought_level value, checked against the selected model at session startup. */ reasoning?: string;
  /** ai, chatbox: approve provider tool permissions automatically. */ autopilot?: boolean;
  /** ai, chatbox: workspace-relative instruction file (AGENTS.md, .agents/agents/x.md). */ agentFile?: string;
  /** skill: workspace-relative SKILL.md path of an existing skill (otherwise `prompt` holds instructions). */ skillId?: string;
  /** mcp: a configured MCP server id (MCP servers panel). */ mcp?: { serverId: string };
  /** browser: a browser session (Browser panel) its connected agents drive. */ browser?: { sessionId: string; name?: string };
  /** http_trigger, socket_trigger, file_trigger */ trigger?: WorkflowTriggerConfig;
  /** text_input: keep the run open waiting for text (default true); otherwise sending reopens a finished run. */ keepOpen?: boolean;
  /** Fan-in policy for converging follow/path connections. */ join?: "all" | "any";
  inputSchema?: WorkflowDataSchema; outputSchema?: WorkflowDataSchema;
  /** Plugin blocks: values of the contribution's settings (never `secret` settings; the runtime
   *  stores those per workflow and block). */
  config?: Record<string, WorkflowSettingValue>;
  /** Plugin blocks: plugin version the block was configured with (a mismatch is a warning). */
  pluginVersion?: string;
}

// ---------------------------------------------------------------- plugin blocks (INC-019)

export type WorkflowSettingValue = string | number | boolean;
export type WorkflowBlockRole = "step" | "trigger" | "capability";
export type WorkflowBlockSettingType = "text" | "textarea" | "number" | "boolean" | "select" | "secret" | "template";
export const WORKFLOW_SETTING_TYPES: WorkflowBlockSettingType[] = ["text", "textarea", "number", "boolean", "select", "secret", "template"];

export interface WorkflowBlockSetting {
  key: string; label: string; type: WorkflowBlockSettingType;
  description?: string; placeholder?: string;
  /** select: the allowed values. */ options?: string[];
  default?: WorkflowSettingValue;
  required?: boolean;
  /** text/textarea: render `{{input}}` and `{{blocks.ID.output}}` before the call (type `template` always does). */
  template?: boolean;
}

/** `manifest.json` → `contributes.workflowBlocks[]`, validated by `collectWorkflowBlocks`. */
export interface WorkflowBlockContribution {
  /** `<pluginId>.<name>`. */ type: PluginBlockType;
  /** Contributing plugin id and version. */ plugin: string; pluginVersion?: string;
  label: string; summary: string;
  /** Palette group (defaults to the plugin name). */ group: string;
  color?: string; iconSvg?: string;
  /** step: runs and returns output; trigger: armed for the run, fires events; capability: adds tools to connected agents. */
  role: WorkflowBlockRole;
  /** Agents may call it with workflow_use_block (step and trigger roles). */ tool: boolean;
  settings: WorkflowBlockSetting[];
  /** Named output paths; empty means plain follow connections. */ routes: string[];
  inputSchema?: WorkflowDataSchema; outputSchema?: WorkflowDataSchema;
  /** What Hato Cloud sees: nothing, the status card, or the card and its actions. Enforced on the host. */
  cloud: "none" | "status" | "interact";
  /** Default run timeout in seconds (a block may override it with timeoutSeconds). */ timeoutSeconds?: number;
}

export interface WorkflowBlockCardAction { id: string; label: string; kind: "button" | "text" | "confirm"; danger?: boolean }
/** Live status of a block, shared by the desktop and Hato Cloud. Data only: never UI trees. */
export interface WorkflowBlockCard {
  status?: string; title?: string;
  fields?: { label: string; value: string }[];
  log?: string[];
  progress?: number;
  actions?: WorkflowBlockCardAction[];
}

export const PLUGIN_BLOCK_TYPE = /^([a-z0-9-]{1,48})\.([A-Za-z0-9_-]{1,48})$/;
/** Plugin id of a contributed block type, or undefined for built-in types. */
export const pluginOfType = (type: string) => PLUGIN_BLOCK_TYPE.exec(type)?.[1];

const SETTING_KEY = /^[A-Za-z][A-Za-z0-9_]{0,47}$/;
const ROUTE = /^[A-Za-z0-9][A-Za-z0-9 _-]{0,39}$/;
const isObj = (x: unknown): x is Record<string, any> => !!x && typeof x === "object" && !Array.isArray(x);
const str = (v: unknown, n: number) => typeof v === "string" ? v.trim().slice(0, n) : "";
const settingValue = (v: unknown): WorkflowSettingValue | undefined =>
  typeof v === "string" ? v.slice(0, 64_000) : typeof v === "number" && Number.isFinite(v) ? v : typeof v === "boolean" ? v : undefined;
const schema = (v: unknown): WorkflowDataSchema | undefined =>
  isObj(v) && ["string", "number", "boolean", "object", "array"].includes(v.type) && JSON.stringify(v).length <= 16_000 ? v as WorkflowDataSchema : undefined;

function normalizeSetting(raw: unknown): WorkflowBlockSetting | undefined {
  if (!isObj(raw) || !SETTING_KEY.test(raw.key) || !WORKFLOW_SETTING_TYPES.includes(raw.type)) return undefined;
  const s: WorkflowBlockSetting = { key: raw.key, label: str(raw.label, 80) || raw.key, type: raw.type };
  if (str(raw.description, 400)) s.description = str(raw.description, 400);
  if (str(raw.placeholder, 200)) s.placeholder = str(raw.placeholder, 200);
  if (s.type === "select") {
    const options = Array.isArray(raw.options) ? [...new Set(raw.options.filter((o: unknown) => typeof o === "string" && o.trim()).map((o: string) => o.trim().slice(0, 80)))].slice(0, 50) as string[] : [];
    if (!options.length) return undefined;
    s.options = options;
  }
  const d = settingValue(raw.default);
  if (d !== undefined && s.type !== "secret" && (s.type !== "select" || s.options!.includes(String(d)))) s.default = d;
  if (raw.required === true) s.required = true;
  if (raw.template === true && (s.type === "text" || s.type === "textarea")) s.template = true;
  return s;
}

/** Validate `contributes.workflowBlocks` of enabled plugins. Malformed entries are skipped, never thrown. */
export function collectWorkflowBlocks(plugins: Pick<PluginInfo, "id" | "name" | "enabled" | "contributes" | "metadata">[]): WorkflowBlockContribution[] {
  const out: WorkflowBlockContribution[] = [], seen = new Set<string>();
  for (const p of Array.isArray(plugins) ? plugins : []) {
    if (!p?.enabled || !isObj(p.contributes) || !Array.isArray(p.contributes.workflowBlocks)) continue;
    const version = typeof p.metadata?.version === "string" ? p.metadata.version : undefined;
    for (const raw of p.contributes.workflowBlocks.slice(0, 50)) {
      if (!isObj(raw) || typeof raw.type !== "string") continue;
      const m = PLUGIN_BLOCK_TYPE.exec(raw.type);
      if (!m || m[1] !== p.id || seen.has(raw.type)) continue;
      const role: WorkflowBlockRole = raw.role === "trigger" || raw.role === "capability" ? raw.role : "step";
      const settings: WorkflowBlockSetting[] = [];
      for (const s of Array.isArray(raw.settings) ? raw.settings.slice(0, 30) : []) {
        const n = normalizeSetting(s);
        if (n && !settings.some(x => x.key === n.key)) settings.push(n);
      }
      const routes = role === "capability" || !Array.isArray(raw.routes) ? []
        : [...new Set(raw.routes.filter((r: unknown) => typeof r === "string" && ROUTE.test(r)) as string[])].slice(0, 12);
      const iconSvg = typeof raw.iconSvg === "string" && raw.iconSvg.length <= 8000 && /^\s*<svg[\s>]/i.test(raw.iconSvg) ? raw.iconSvg : undefined;
      const color = typeof raw.color === "string" && /^#[0-9a-f]{6}$/i.test(raw.color) ? raw.color : undefined;
      const timeout = typeof raw.timeoutSeconds === "number" && raw.timeoutSeconds >= 1 ? Math.min(Math.round(raw.timeoutSeconds), 86_400) : undefined;
      const c: WorkflowBlockContribution = {
        type: raw.type as PluginBlockType, plugin: p.id, ...(version ? { pluginVersion: version } : {}),
        label: str(raw.label, 60) || m[2], summary: str(raw.summary, 400), group: str(raw.group, 40) || p.name || p.id,
        ...(color ? { color } : {}), ...(iconSvg ? { iconSvg } : {}),
        role, tool: role !== "capability" && raw.tool !== false, settings, routes,
        ...(schema(raw.inputSchema) ? { inputSchema: schema(raw.inputSchema) } : {}), ...(schema(raw.outputSchema) ? { outputSchema: schema(raw.outputSchema) } : {}),
        cloud: raw.cloud === "none" || raw.cloud === "interact" ? raw.cloud : "status",
        ...(timeout ? { timeoutSeconds: timeout } : {}),
      };
      seen.add(c.type); out.push(c);
    }
  }
  return out;
}

const CARD_LIMITS = { fields: 8, log: 20, actions: 6 };
/** Bound a card supplied by a plugin: at most 8 fields and a 20-line log tail, values trimmed. */
export function normalizeBlockCard(raw: unknown): WorkflowBlockCard | undefined {
  if (!isObj(raw)) return undefined;
  const c: WorkflowBlockCard = {};
  if (str(raw.status, 120)) c.status = str(raw.status, 120);
  if (str(raw.title, 200)) c.title = str(raw.title, 200);
  if (Array.isArray(raw.fields)) {
    const fields = raw.fields.filter(isObj).slice(0, CARD_LIMITS.fields).map(f => ({ label: str(f.label, 60), value: String(f.value ?? "").slice(0, 500) })).filter(f => f.label);
    if (fields.length) c.fields = fields;
  }
  if (Array.isArray(raw.log)) {
    const log = raw.log.filter((l: unknown) => typeof l === "string").slice(-CARD_LIMITS.log).map((l: string) => l.slice(0, 500));
    if (log.length) c.log = log;
  }
  if (typeof raw.progress === "number" && Number.isFinite(raw.progress)) c.progress = Math.min(Math.max(raw.progress, 0), 1);
  if (Array.isArray(raw.actions)) {
    const actions = raw.actions.filter(isObj).filter(a => typeof a.id === "string" && SETTING_KEY.test(a.id) && str(a.label, 40)).slice(0, CARD_LIMITS.actions)
      .map(a => ({ id: a.id as string, label: str(a.label, 40), kind: (a.kind === "text" || a.kind === "confirm" ? a.kind : "button") as WorkflowBlockCardAction["kind"], ...(a.danger === true ? { danger: true } : {}) }));
    if (actions.length) c.actions = actions;
  }
  return Object.keys(c).length ? c : undefined;
}

/** Append a line to a card's bounded log tail. */
export function appendCardLog(card: WorkflowBlockCard | undefined, line: string): WorkflowBlockCard {
  return { ...(card || {}), log: [...(card?.log || []), line.slice(0, 500)].slice(-CARD_LIMITS.log) };
}

// Contributions known to this bundle: each consumer registers what its run machine reports.
let registered: WorkflowBlockContribution[] = [];
export function setWorkflowBlockContributions(list: WorkflowBlockContribution[]) { registered = Array.isArray(list) ? list : []; }
export const workflowBlockContributions = () => registered;
export const pluginBlock = (type: string, contributions: WorkflowBlockContribution[] = registered) => contributions.find(c => c.type === type);

/** Setting values for a call: defaults filled in, template text rendered. Secrets are not included. */
export function renderBlockConfig(c: WorkflowBlockContribution, config: Record<string, WorkflowSettingValue> | undefined, input: string, outputs: Map<string, string> | Record<string, string>) {
  const out: Record<string, WorkflowSettingValue> = {};
  for (const s of c.settings) {
    if (s.type === "secret") continue;
    let v = config?.[s.key] ?? s.default;
    if (v === undefined) continue;
    if (typeof v === "string" && (s.type === "template" || s.template)) v = renderPrompt(v, input, outputs);
    if (s.type === "number" && typeof v !== "number") v = Number(v);
    if (s.type === "boolean" && typeof v !== "boolean") v = v === "true";
    out[s.key] = v;
  }
  return out;
}

/** Drop values of secret settings from block configs: they never belong in a definition. */
export function stripSecretConfig(def: WorkflowDefinition, contributions: WorkflowBlockContribution[] = registered) {
  for (const b of def.blocks) {
    const c = b.config && pluginBlock(b.type, contributions);
    if (!c) continue;
    for (const s of c.settings) if (s.type === "secret") delete b.config![s.key];
    if (!Object.keys(b.config!).length) delete b.config;
  }
  return def;
}

/** A run as Hato Cloud may see it: plugin blocks with `cloud: "none"` lose their card, output and
 *  log; `status` blocks keep the card without actions. Enforced by the host before syncing. */
export function cloudRunView<T extends { definition: WorkflowDefinition; blocks: WorkflowBlockState[] }>(run: T, contributions: WorkflowBlockContribution[] = registered): T {
  const policy = new Map(run.definition.blocks.map(b => [b.id, pluginBlock(b.type, contributions)?.cloud ?? (pluginOfType(b.type) ? "none" : "interact")]));
  return { ...run, blocks: run.blocks.map(s => {
    const p = policy.get(s.blockId);
    if (p === "none") return { ...s, card: undefined, output: undefined, input: undefined, prompt: undefined, log: [] };
    if (p === "status" && s.card?.actions) return { ...s, card: { ...s.card, actions: undefined } };
    return s;
  }) };
}

export type WorkflowEdgeType = "follow" | "use" | "path" | "queue";
export interface WorkflowEdge {
  id: string; from: string; to: string;
  /** follow (default): run `to` with this block's output. use: `to` is a tool of `from`. path: an AI-chosen route.
   *  queue: like follow, but while `to` is busy outputs wait in a FIFO and run one at a time. */
  type?: WorkflowEdgeType;
  /** path: the route name the source chooses. */ label?: string;
  /** Mark a connection that intentionally closes a cycle. */ loop?: boolean;
  /** use: how long a tool call waits before returning timed_out (default 300 s). */ timeoutMs?: number;
  /** queue: maximum waiting items on this connection (default 100); further items are rejected. */ queueLimit?: number;
}

export interface WorkflowSettings { maxLoopCount?: number; maxSteps?: number; outputLimitChars?: number; promptLimitChars?: number; maxRunDurationMs?: number }

export interface WorkflowDefinition {
  id: string; name: string; description?: string; version: number; createdAt: string; updatedAt: string;
  settings?: WorkflowSettings; blocks: WorkflowBlock[]; edges: WorkflowEdge[];
}

export interface WorkflowIssue { code: string; message: string; blockId?: string; edgeId?: string; severity?: "error" | "warning" }

export type WorkflowBlockStatus = "idle" | "queued" | "running" | "succeeded" | "failed" | "cancelled" | "skipped"
  | "waiting_timer" | "waiting_trigger" | "waiting_input" | "awaiting_user_input" | "awaiting_permission";
export type WorkflowRunStatus = "running" | "waiting" | "succeeded" | "failed" | "cancelled";

/** A run that is still open, as summarized for the activity rail (`persistent-agents.workflows`). */
export interface WorkflowActiveRun {
  runId: string; workflowId: string; name: string; projectId: string; workspaceId: string;
  status: "running" | "waiting"; createdAt: string;
  /** Blocks currently running, triggers armed and Text Inputs waiting for text. */
  running: number; armed: number; inputs: number;
  /** Blocks waiting on the user: a question to answer or a permission to approve. */
  attention: { blockId: string; label: string; kind: "question" | "permission"; text?: string }[];
}

export interface WorkflowLog { at: string; kind: "lifecycle" | "prompt" | "response" | "error" | "tool"; text: string }
export interface WorkflowChatMessage { id: string; role: "user" | "assistant"; text: string; at: string }
export interface WorkflowMeetingMessage { seq: number; blockId: string; author: string; text: string; at: string; kind?: "status"; participantStatus?: WorkflowBlockStatus }

export interface WorkflowBlockState {
  blockId: string; status: WorkflowBlockStatus;
  startedAt?: string; completedAt?: string; runs: number;
  input?: string; prompt?: string; output?: string; error?: string;
  /** Background agent session (agent-runner id) for ai/chatbox blocks. */ sessionId?: string;
  /** The block prompt last delivered to its session; a hot-updated prompt is re-sent once. */ appliedPrompt?: string;
  /** Signature of the session-level configuration (provider, model, MCP servers) the session runs with. */ sessionConfig?: string;
  selectedRoute?: string; question?: string; pauseId?: string; waitingUntil?: string;
  /** Bound HTTP URL, socket endpoint or watched file/pipe path while a trigger block is armed. */ triggerEndpoint?: string;
  /** Inputs waiting on incoming queue connections while this block is busy. */ queueDepth?: number;
  permissionId?: string; chat?: WorkflowChatMessage[];
  /** Last referenced excerpts delivered to this chatbox session. */
  referenceContext?: { sessionId: string; values: Record<string, string> };
  /** Live session projection supplied by the desktop gateway; does not change run status. */
  agentMessages?: ChatMessage[];
  agentHistoryBefore?: number | null;
  agentActivity?: { status: string; text: string; permissionId?: string };
  meeting?: { seq: number; messages: WorkflowMeetingMessage[]; cursors: Record<string, number> };
  /** Live status card (plugin blocks set it with blockUpdate). */ card?: WorkflowBlockCard;
  /** Kind of the pending question: free text (default), yes/no or a choice of options. */
  ask?: { kind: "text" | "yesno" | "choice"; options?: string[] };
  log: WorkflowLog[];
}

export interface WorkflowRunEnv {
  projectId: string; workspaceId: string; workspaceName: string; root: string; machineId: string;
  daemon?: { bin: string; dir: string };
  profiles: AgentProfile[]; defaultProfileId: string; claudeSubscription: boolean;
  mcpServers: AgentMcp[];
  /** Provider-ready configurations, including fresh remote authorization. */
  mcpConfigs?: Record<string, any>;
}

/** Actual payload boundaries, retained in order so polling cannot lose fast calls. */
export interface WorkflowTransfer {
  seq: number; callId: string; edgeId: string; phase: "send" | "return" | "flow";
  at: string; action?: string; chars: number; error?: boolean;
}
export interface WorkflowRun {
  id: string; workflowId: string; workflowName: string; projectId: string; workspaceId: string;
  status: WorkflowRunStatus; input: string; startBlockId?: string;
  createdAt: string; completedAt?: string; error?: string;
  definition: WorkflowDefinition; blocks: WorkflowBlockState[]; transfers?: WorkflowTransfer[];
}

/** Catalog entry: labels, behavior summary and which fields a block uses. Plugin entries carry their contribution. */
export interface WorkflowBlockInfo {
  type: WorkflowBlockType | PluginBlockType; label: string; summary: string; fields: string[]; tool: boolean;
  plugin?: WorkflowBlockContribution;
}
/** Presentation-neutral catalog of built-in blocks. Use `blockCatalog` for the merged catalog. */
export const WORKFLOW_BLOCKS: (WorkflowBlockInfo & { type: WorkflowBlockType })[] = [
  { type: "start_button", label: "Start button", summary: "Starts the run with its prompt as the input.", fields: ["prompt"], tool: false },
  { type: "start_input", label: "Start with text", summary: "Starts the run with text typed when it is run.", fields: [], tool: false },
  { type: "http_trigger", label: "HTTP Trigger", summary: "Listens on a loopback HTTP endpoint; armed on workflow start and passes matching requests to followers.", fields: ["trigger", "prompt"], tool: true },
  { type: "socket_trigger", label: "Socket Trigger", summary: "Listens on a loopback TCP port or Unix socket; armed on workflow start and passes incoming messages to followers.", fields: ["trigger", "prompt"], tool: true },
  { type: "file_trigger", label: "File/Pipe Trigger", summary: "Watches a workspace file or named pipe (FIFO); armed on workflow start and passes edits or pipe data to followers.", fields: ["trigger", "prompt"], tool: true },
  { type: "text_input", label: "Text Input", summary: "Type text into a running workflow at any time; each Send passes it to connected blocks.", fields: ["prompt", "description", "keepOpen"], tool: false },
  { type: "ai", label: "AI Agent", summary: "A background agent session that runs its prompt template and returns its final answer.", fields: ["prompt", "profileId", "model", "reasoning", "autopilot", "agentFile"], tool: true },
  { type: "chatbox", label: "Chatbox", summary: "A persistent conversation; every outgoing connection is a tool it can call.", fields: ["prompt", "profileId", "model", "reasoning", "autopilot", "agentFile"], tool: true },
  { type: "skill", label: "SKILL", summary: "Reusable instructions, custom or loaded from a workspace SKILL.md.", fields: ["description", "prompt", "skillId"], tool: true },
  { type: "text", label: "Fixed text", summary: "Fixed text (supports templates) passed on or returned to the caller.", fields: ["prompt"], tool: true },
  { type: "markdown", label: "Markdown document", summary: "Renders its template, or its input, as a Markdown document.", fields: ["prompt"], tool: true },
  { type: "script", label: "Script execution", summary: "Runs a shell command in the workspace; stdin and $HATO_WORKFLOW_INPUT receive the input.", fields: ["command", "timeoutSeconds"], tool: true },
  { type: "run_app", label: "Run App", summary: "Starts, checks, kills or tails a named long-lived app.", fields: ["command", "app"], tool: true },
  { type: "timer", label: "Timer", summary: "Waits, then passes its input to follow connections. Used as a tool it arms and returns at once.", fields: ["seconds"], tool: true },
  { type: "user_prompt", label: "User Prompt", summary: "Asks the user a question and returns the typed answer.", fields: ["prompt"], tool: true },
  { type: "yes_no_prompt", label: "Yes/No Prompt", summary: "Asks the user and returns \"yes\" or \"no\" (also selects a yes/no path).", fields: ["prompt"], tool: true },
  { type: "meeting", label: "Meeting", summary: "A shared, attributed discussion between connected agents.", fields: ["description"], tool: true },
  { type: "terminal_control", label: "Terminal Control", summary: "Gives connected agents the workspace terminal tools (list, read, write).", fields: [], tool: true },
  { type: "task_controls", label: "Task controls", summary: "Gives connected agents the Git task tools (list, create, start agent).", fields: [], tool: true },
  { type: "mcp", label: "MCP server", summary: "Attaches a configured or built-in Hato MCP server to connected agents.", fields: ["mcp"], tool: true },
  { type: "browser", label: "Browser", summary: "Gives connected agents a persistent browser session (pages, clicks, typing, screenshots, network), shown live on the block.", fields: ["browser"], tool: true },
];
/** Hato's built-in MCP servers an MCP block can attach besides user-configured ones. Workspace tools
 *  run beside the agent (background agents, terminals, Git tasks); desktop tools reach the open Hato
 *  desktop (application and module tools). Endpoints are issued per session, never stored. */
export const INTERNAL_MCP_SERVERS: AgentMcp[] = [
  { id: "internal-remote-mcp", name: "Hato · workspace tools (agents, terminals, tasks)", command: "", args: [], env: [] },
  { id: "internal-local-mcp", name: "Hato · desktop tools (desktop must be open)", command: "", args: [], env: [] },
];
export const isInternalMcp = (id?: string) => INTERNAL_MCP_SERVERS.some(m => m.id === id);
/** Built-in blocks followed by plugin contributions (the palette, block info and validation use this). */
export function blockCatalog(contributions: WorkflowBlockContribution[] = registered): WorkflowBlockInfo[] {
  return [...WORKFLOW_BLOCKS, ...contributions.map(c => ({ type: c.type, label: c.label, summary: c.summary, fields: ["config"], tool: c.tool, plugin: c }))];
}
export const blockInfo = (type: string, contributions: WorkflowBlockContribution[] = registered): WorkflowBlockInfo | undefined =>
  WORKFLOW_BLOCKS.find(b => b.type === type) || blockCatalog(contributions).find(b => b.type === type);
const AGENT_TYPES = new Set(["ai", "chatbox"]);
export const isAgentBlock = (b: { type: string }) => AGENT_TYPES.has(b.type);
/** Blocks that only add capabilities to connected agents and never execute themselves. */
export const isCapabilityBlock = (b: { type: string }) => b.type === "terminal_control" || b.type === "task_controls" || b.type === "mcp" || b.type === "browser"
  || pluginBlock(b.type)?.role === "capability";
/** MCP server a capability block attaches to its connected agents (browser blocks use the desktop tools). */
export const capabilityMcpServer = (b: { type: string; mcp?: { serverId: string } }): string | undefined =>
  b.type === "mcp" ? b.mcp?.serverId : b.type === "browser" ? "internal-local-mcp" : undefined;
export const isStartBlock = (b: { type: string }) => b.type === "start_button" || b.type === "start_input";
const TRIGGER_TYPES = new Set(["http_trigger", "socket_trigger", "file_trigger"]);
/** Built-in listener triggers (HTTP, socket, file/pipe) with a `trigger` configuration. */
export const isBuiltinTrigger = (b: { type: string }) => TRIGGER_TYPES.has(b.type);
export const isTriggerBlock = (b: { type: string }) => TRIGGER_TYPES.has(b.type) || pluginBlock(b.type)?.role === "trigger";
/** Blocks that wait for outside events during a run instead of running as roots. */
export const isEventSource = (b: { type: string }) => isTriggerBlock(b) || b.type === "text_input";
export const edgeType = (e: WorkflowEdge): WorkflowEdgeType => e.type || "follow";

const ID = /^[A-Za-z0-9][A-Za-z0-9_-]{0,79}$/;
const now = () => new Date().toISOString();
const clip = (v: unknown, n: number) => typeof v === "string" ? v.slice(0, n) : "";
const num = (v: unknown) => typeof v === "number" && Number.isFinite(v) ? v : undefined;

const TRIGGER_TYPE_ALIASES: Record<string, WorkflowBlockType> = {
  file_pipe_trigger: "file_trigger",
  file_edited_trigger: "file_trigger",
  pipe_trigger: "file_trigger",
};

/** Normalize trigger configuration from a nested `trigger` object and/or flat block fields. */
export function normalizeTriggerConfig(raw: any): WorkflowTriggerConfig | undefined {
  if (!raw || typeof raw !== "object") return undefined;
  const src = raw.trigger && typeof raw.trigger === "object" ? { ...raw, ...raw.trigger } : raw;
  const t: WorkflowTriggerConfig = {};
  if (num(src.port) !== undefined) t.port = Math.round(num(src.port)!);
  if (typeof src.path === "string" && src.path.trim()) t.path = clip(src.path.trim(), 500);
  if (typeof src.method === "string" && src.method.trim()) t.method = clip(src.method.trim().toUpperCase(), 20);
  const sc = num(src.statusCode ?? src.status_code);
  if (sc !== undefined) t.statusCode = Math.round(sc);
  const rb = src.responseBody ?? src.response_body;
  if (typeof rb === "string") t.responseBody = clip(rb, 64_000);
  if (typeof src.secret === "string" && src.secret) t.secret = clip(src.secret, 400);
  if (src.protocol === "tcp" || src.protocol === "unix") t.protocol = src.protocol;
  if (src.framing === "line" || src.framing === "message" || src.framing === "eof") t.framing = src.framing;
  if (src.mode === "auto" || src.mode === "file" || src.mode === "pipe") t.mode = src.mode;
  const cim = src.createIfMissing ?? src.create_if_missing;
  if (typeof cim === "boolean") t.createIfMissing = cim;
  if (typeof src.continuous === "boolean") t.continuous = src.continuous;
  const me = num(src.maxEvents ?? src.max_events);
  if (me !== undefined) t.maxEvents = Math.round(me);
  return Object.keys(t).length ? t : undefined;
}

/** Coerce untrusted JSON (designer, import, agent writes) into a definition. Unknown fields are dropped. */
export function normalizeDefinition(raw: any, fallback?: Partial<WorkflowDefinition>): WorkflowDefinition {
  if (!raw || typeof raw !== "object") throw new Error("A workflow definition must be a JSON object");
  if (raw.blocks !== undefined && !Array.isArray(raw.blocks)) throw new Error("blocks must be an array");
  if (raw.edges !== undefined && !Array.isArray(raw.edges)) throw new Error("edges must be an array");
  if ((raw.blocks?.length || 0) > 300 || (raw.edges?.length || 0) > 1000) throw new Error("A workflow is limited to 300 blocks and 1000 connections");
  const blocks: WorkflowBlock[] = (raw.blocks || []).map((b: any, i: number) => {
    const rawType = String(b?.type || "");
    const type = (TRIGGER_TYPE_ALIASES[rawType] || rawType) as WorkflowBlockType;
    const block: WorkflowBlock = {
      id: clip(b?.id, 80) || `block-${i + 1}`, type,
      label: clip(b?.label, 200), prompt: clip(b?.prompt, 200_000),
      position: { x: Math.round(num(b?.position?.x) ?? 40 + (i % 5) * 260), y: Math.round(num(b?.position?.y) ?? 40 + Math.floor(i / 5) * 170) },
    };
    if (typeof b?.description === "string") block.description = clip(b.description, 4000);
    if (typeof b?.command === "string") block.command = clip(b.command, 64_000);
    if (num(b?.timeoutSeconds) !== undefined) block.timeoutSeconds = num(b.timeoutSeconds);
    if (num(b?.seconds) !== undefined) block.seconds = num(b.seconds);
    if (b?.app && typeof b.app === "object") block.app = {
      name: clip(b.app.name, 80), ...(Array.isArray(b.app.actions) ? { actions: b.app.actions.filter((a: any) => ["start", "status", "kill", "tail"].includes(a)) } : {}),
      ...(["start", "status", "kill", "tail"].includes(b.app.action) ? { action: b.app.action } : {}), ...(num(b.app.lines) ? { lines: num(b.app.lines) } : {}),
    };
    for (const k of ["profileId", "provider", "model", "reasoning", "agentFile", "skillId"] as const) if (typeof b?.[k] === "string" && b[k]) (block as any)[k] = clip(b[k], 400);
    // HatoPad agent references ({scope,name}) have no Hato equivalent; workspace files are kept.
    if (!block.agentFile && b?.agent && b.agent.scope === "workspace" && typeof b.agent.name === "string") block.agentFile = `.agents/agents/${clip(b.agent.name, 180)}`;
    if (typeof b?.autopilot === "boolean") block.autopilot = b.autopilot;
    if (b?.mcp && typeof b.mcp.serverId === "string") block.mcp = { serverId: clip(b.mcp.serverId, 120) };
    if (b?.browser && typeof b.browser.sessionId === "string") block.browser = { sessionId: clip(b.browser.sessionId, 80), ...(typeof b.browser.name === "string" ? { name: clip(b.browser.name, 80) } : {}) };
    if (isBuiltinTrigger(block)) {
      const trigger = normalizeTriggerConfig(b);
      if (trigger) block.trigger = trigger;
    }
    if (block.type === "text_input" && typeof b?.keepOpen === "boolean") block.keepOpen = b.keepOpen;
    if (b?.join === "any" || b?.join === "all") block.join = b.join;
    if (b?.inputSchema && typeof b.inputSchema === "object") block.inputSchema = b.inputSchema;
    if (b?.outputSchema && typeof b.outputSchema === "object") block.outputSchema = b.outputSchema;
    if (pluginOfType(type)) {
      if (isObj(b?.config)) {
        const config: Record<string, WorkflowSettingValue> = {};
        for (const [k, v] of Object.entries(b.config).slice(0, 30)) { const value = settingValue(v); if (SETTING_KEY.test(k) && value !== undefined) config[k] = value; }
        if (Object.keys(config).length) block.config = config;
      }
      if (typeof b?.pluginVersion === "string" && b.pluginVersion) block.pluginVersion = clip(b.pluginVersion, 40);
    }
    return block;
  });
  const edges: WorkflowEdge[] = (raw.edges || []).map((e: any, i: number) => {
    const edge: WorkflowEdge = { id: clip(e?.id, 120) || `edge-${i + 1}`, from: clip(e?.from, 80), to: clip(e?.to, 80) };
    if (["follow", "use", "path", "queue"].includes(e?.type)) edge.type = e.type;
    if (num(e?.queueLimit) !== undefined) edge.queueLimit = Math.round(num(e.queueLimit)!);
    if (typeof e?.label === "string" && e.label) edge.label = clip(e.label, 80);
    if (e?.loop === true) edge.loop = true;
    if (num(e?.timeoutMs)) edge.timeoutMs = num(e.timeoutMs);
    return edge;
  });
  const settings: WorkflowSettings = {};
  for (const k of ["maxLoopCount", "maxSteps", "outputLimitChars", "promptLimitChars", "maxRunDurationMs"] as const) if (num(raw.settings?.[k]) !== undefined) settings[k] = num(raw.settings[k]);
  return {
    id: clip(raw.id, 80) || fallback?.id || crypto.randomUUID(), name: clip(raw.name, 200).trim() || fallback?.name || "Untitled workflow",
    ...(typeof raw.description === "string" ? { description: clip(raw.description, 4000) } : {}),
    version: num(raw.version) ?? fallback?.version ?? 1, createdAt: clip(raw.createdAt, 40) || fallback?.createdAt || now(), updatedAt: now(),
    ...(Object.keys(settings).length ? { settings } : {}), blocks, edges,
  };
}

const reaches = (edges: WorkflowEdge[], from: string, to: string) => {
  const seen = new Set<string>(), stack = [from];
  while (stack.length) {
    const c = stack.pop()!;
    if (c === to) return true;
    if (seen.has(c)) continue;
    seen.add(c);
    for (const e of edges) if (e.from === c && edgeType(e) !== "use") stack.push(e.to);
  }
  return false;
};

/** Graph validation. Errors block a run; warnings are advice. Saving keeps invalid drafts. */
/** What the run's machine offers. `blocks` defaults to the contributions registered in this bundle;
 *  `plugins` (id, enabled) distinguishes a disabled plugin from a missing one. */
export interface WorkflowAvailability {
  profiles?: { id: string; provider?: string }[]; mcps?: { id: string }[];
  blocks?: WorkflowBlockContribution[]; plugins?: { id: string; enabled: boolean }[];
}
export function validateWorkflow(def: WorkflowDefinition, available?: WorkflowAvailability): WorkflowIssue[] {
  const contributions = available?.blocks ?? registered;
  const issues: WorkflowIssue[] = [];
  const err = (code: string, message: string, extra: Partial<WorkflowIssue> = {}) => issues.push({ code, message, severity: "error", ...extra });
  const warn = (code: string, message: string, extra: Partial<WorkflowIssue> = {}) => issues.push({ code, message, severity: "warning", ...extra });
  if (!def.blocks.length) err("empty", "Add at least one block before running this workflow");
  const ids = new Set<string>();
  for (const b of def.blocks) {
    const name = b.label || b.id;
    if (!ID.test(b.id)) err("invalid-id", `Block ID '${b.id}' must start with a letter or digit and use letters, digits, _ or -`, { blockId: b.id });
    if (ids.has(b.id)) err("duplicate-id", `Block ID '${b.id}' is duplicated`, { blockId: b.id });
    ids.add(b.id);
    const info = blockInfo(b.type, contributions);
    const pluginId = pluginOfType(b.type);
    if (!info && pluginId) {
      const disabled = available?.plugins?.some(p => p.id === pluginId && !p.enabled);
      err("plugin-missing", disabled ? `Plugin ${pluginId} is disabled on this machine ('${name}')` : `Plugin ${pluginId} is not installed on this machine ('${name}')`, { blockId: b.id });
      continue;
    }
    if (!info) { err("unsupported-type", `Block '${name}' has unsupported type '${b.type}'`, { blockId: b.id }); continue; }
    if (info.plugin) validatePluginBlock(b, info.plugin, name, err, warn);
    if (!b.label.trim()) err("empty-label", "Every block needs a name", { blockId: b.id });
    if (["ai", "start_button", "user_prompt", "yes_no_prompt"].includes(b.type) && !b.prompt.trim()) err("empty-prompt", `Block '${name}' needs a prompt`, { blockId: b.id });
    if (b.type === "skill" && !b.skillId && !b.prompt.trim()) err("empty-prompt", `Skill '${name}' needs instructions or an existing skill`, { blockId: b.id });
    if (b.type === "skill" && !b.description?.trim()) warn("skill-description", `Skill '${name}' should describe when to use it`, { blockId: b.id });
    if (b.type === "skill" && b.skillId && (b.skillId.startsWith("/") || b.skillId.split("/").includes("..") || !b.skillId.endsWith(".md")))
      err("invalid-skill", `Skill '${name}' must reference a workspace-relative SKILL.md file`, { blockId: b.id });
    if ((b.type === "script" || b.type === "run_app") && !b.command?.trim()) err("empty-command", `Block '${name}' needs a shell command`, { blockId: b.id });
    if (b.type === "script" && b.timeoutSeconds !== undefined && !(b.timeoutSeconds >= 1 && b.timeoutSeconds <= 86_400)) err("invalid-timeout", `Script '${name}' timeout must be 1–86400 seconds`, { blockId: b.id });
    if (b.type === "run_app" && !/^[A-Za-z0-9][A-Za-z0-9_.-]{0,79}$/.test(b.app?.name || "")) err("invalid-app", `Run App '${name}' needs an app name (letters, digits, . _ -)`, { blockId: b.id });
    if (b.type === "timer" && !(Number.isInteger(b.seconds) && b.seconds! >= 0 && b.seconds! <= 7 * 86_400)) err("invalid-timer", `Timer '${name}' needs whole seconds from 0 to 604800`, { blockId: b.id });
    if (b.type === "mcp" && !b.mcp?.serverId) err("invalid-mcp", `MCP block '${name}' needs a configured server`, { blockId: b.id });
    if (b.type === "mcp" && b.mcp?.serverId && available?.mcps && !available.mcps.some(m => m.id === b.mcp!.serverId)) warn("unavailable-mcp", `MCP server for '${name}' is not configured or enabled`, { blockId: b.id });
    if (b.type === "browser" && !b.browser?.sessionId) err("invalid-browser", `Browser block '${name}' needs a browser session`, { blockId: b.id });
    if (b.type === "browser" && available?.mcps && !available.mcps.some(m => m.id === "internal-local-mcp")) warn("unavailable-browser", `Browser block '${name}' needs the Hato desktop tools, which this workspace cannot reach`, { blockId: b.id });
    if (b.type === "http_trigger") {
      const p = b.trigger?.port;
      if (p !== undefined && p !== 0 && !(Number.isInteger(p) && p >= 1024 && p <= 65535)) err("invalid-trigger", `HTTP Trigger '${name}' port must be 0 (auto) or 1024–65535`, { blockId: b.id });
      const sc = b.trigger?.statusCode;
      if (sc !== undefined && !(Number.isInteger(sc) && sc >= 100 && sc <= 599)) err("invalid-trigger", `HTTP Trigger '${name}' status code must be 100–599`, { blockId: b.id });
      if (b.trigger?.path && !b.trigger.path.startsWith("/")) err("invalid-trigger", `HTTP Trigger '${name}' path must start with /`, { blockId: b.id });
    }
    if (b.type === "socket_trigger") {
      const proto = b.trigger?.protocol || (b.trigger?.path && !b.trigger?.port ? "unix" : "tcp");
      if (proto === "unix") {
        if (!b.trigger?.path?.trim()) err("invalid-trigger", `Socket Trigger '${name}' needs a Unix socket path`, { blockId: b.id });
        else if (b.trigger.path.split("/").includes("..")) err("invalid-trigger", `Socket Trigger '${name}' path cannot contain '..'`, { blockId: b.id });
      } else {
        const p = b.trigger?.port;
        if (p !== undefined && p !== 0 && !(Number.isInteger(p) && p >= 1024 && p <= 65535)) err("invalid-trigger", `Socket Trigger '${name}' port must be 0 (auto) or 1024–65535`, { blockId: b.id });
      }
    }
    if (b.type === "file_trigger") {
      if (!b.trigger?.path?.trim()) err("invalid-trigger", `File/Pipe Trigger '${name}' needs a file or pipe path`, { blockId: b.id });
      else if (b.trigger.path.startsWith("/") || b.trigger.path.split("/").includes("..")) err("invalid-trigger", `File/Pipe Trigger '${name}' path must be workspace-relative`, { blockId: b.id });
    }
    if (isAgentBlock(b) && available?.profiles) {
      const ok = b.profileId ? available.profiles.some(p => p.id === b.profileId) : b.provider ? available.profiles.some(p => p.provider === b.provider) : available.profiles.length > 0;
      if (!ok) err("unavailable-provider", `No enabled AI provider matches '${name}' on this machine`, { blockId: b.id });
    }
    if (isAgentBlock(b) && b.agentFile && (b.agentFile.startsWith("/") || b.agentFile.split("/").includes(".."))) err("invalid-agent", `Agent file of '${name}' must be workspace-relative`, { blockId: b.id });
  }
  const edgeIds = new Set<string>(), pairs = new Set<string>();
  for (const e of def.edges) {
    if (edgeIds.has(e.id)) err("duplicate-edge-id", `Connection ID '${e.id}' is duplicated`, { edgeId: e.id });
    edgeIds.add(e.id);
    const from = def.blocks.find(b => b.id === e.from), to = def.blocks.find(b => b.id === e.to);
    if (!from || !to) { err("missing-endpoint", `Connection '${e.id}' references a missing block`, { edgeId: e.id }); continue; }
    if (e.from === e.to) err("self-edge", `Block '${from.label}' cannot connect to itself`, { edgeId: e.id });
    const pair = `${e.from}>${e.to}>${edgeType(e)}>${e.label || ""}`;
    if (pairs.has(pair)) err("duplicate-edge", `Duplicate connection from '${from.label}' to '${to.label}'`, { edgeId: e.id });
    pairs.add(pair);
    const t = edgeType(e);
    if (t === "use" && !isAgentBlock(from)) err("invalid-use", `Only AI Agent and Chatbox blocks can use '${to.label}' as a tool`, { edgeId: e.id });
    if (t === "use" && isStartBlock(to)) err("invalid-use", "Start blocks cannot be used as tools", { edgeId: e.id });
    const fromPlugin = pluginBlock(from.type, contributions), toPlugin = pluginBlock(to.type, contributions);
    if (t === "path" && from.type !== "ai" && from.type !== "yes_no_prompt" && !fromPlugin?.routes.length) err("route-label", `Paths start at an AI Agent, a Yes/No Prompt or a block with named routes ('${from.label}')`, { edgeId: e.id });
    if (t === "path" && fromPlugin?.routes.length && e.label && !fromPlugin.routes.includes(e.label)) err("route-label", `'${from.label}' routes are named ${fromPlugin.routes.join(", ")}`, { edgeId: e.id });
    if (t === "use" && toPlugin && !toPlugin.tool && toPlugin.role !== "capability") err("invalid-use", `'${to.label}' cannot be used as a tool`, { edgeId: e.id });
    if (t !== "use" && toPlugin?.role === "trigger") err("invalid-follow", `Trigger '${to.label}' fires on its own events and cannot have incoming connections`, { edgeId: e.id });
    if (t === "path" && !e.label?.trim()) err("route-label", `Path from '${from.label}' needs a route name`, { edgeId: e.id });
    if (t === "path" && from.type === "yes_no_prompt" && e.label && !["yes", "no"].includes(e.label)) err("route-label", "Yes/No paths are named yes or no", { edgeId: e.id });
    if (t !== "use" && from.type !== "chatbox" && isCapabilityBlock(to)) err("invalid-capability", `'${to.label}' adds tools to agents; connect it with a Use connection`, { edgeId: e.id });
    if (t !== "use" && isStartBlock(to)) err("invalid-follow", "Start blocks cannot have incoming connections", { edgeId: e.id });
    if (to.type === "text_input") err("invalid-follow", `Text Input '${to.label}' is typed into by the user and cannot have incoming connections`, { edgeId: e.id });
    if (t === "queue" && e.queueLimit !== undefined && !(Number.isInteger(e.queueLimit) && e.queueLimit >= 1 && e.queueLimit <= 10_000)) err("invalid-queue", `Queue '${from.label}' → '${to.label}' limit must be 1–10000`, { edgeId: e.id });
    if (t === "queue" && isTriggerBlock(to)) err("invalid-queue", `Triggers cannot receive queue connections ('${to.label}')`, { edgeId: e.id });
    if (t !== "use" && from.type === "chatbox") warn("chatbox-follow", `Chatbox '${from.label}' exposes every outgoing connection as a tool; follow connections do not run automatically`, { edgeId: e.id });
    if (t !== "use" && !e.loop && reaches(def.edges.filter(x => x.id !== e.id), e.to, e.from) && !["timer", "user_prompt", "yes_no_prompt"].includes(from.type) && !isTriggerBlock(from) && !isAgentBlock(to))
      warn("cycle", `Connection '${from.label}' → '${to.label}' closes a cycle; mark it as a loop if intended`, { edgeId: e.id });
  }
  return issues;
}
function validatePluginBlock(b: WorkflowBlock, c: WorkflowBlockContribution, name: string,
  err: (code: string, message: string, extra?: Partial<WorkflowIssue>) => void, warn: (code: string, message: string, extra?: Partial<WorkflowIssue>) => void) {
  for (const s of c.settings) {
    const v = b.config?.[s.key];
    if (s.type === "secret") continue;
    if (s.required && (v === undefined || v === "") && s.default === undefined) err("missing-setting", `'${name}' needs ${s.label}`, { blockId: b.id });
    if (v === undefined || v === "") continue;
    if (s.type === "select" && !s.options!.includes(String(v))) err("invalid-setting", `${s.label} of '${name}' must be one of ${s.options!.join(", ")}`, { blockId: b.id });
    if (s.type === "number" && !Number.isFinite(Number(v))) err("invalid-setting", `${s.label} of '${name}' must be a number`, { blockId: b.id });
  }
  if (b.timeoutSeconds !== undefined && !(b.timeoutSeconds >= 1 && b.timeoutSeconds <= 86_400)) err("invalid-timeout", `'${name}' timeout must be 1–86400 seconds`, { blockId: b.id });
  if (b.pluginVersion && c.pluginVersion && b.pluginVersion !== c.pluginVersion)
    warn("plugin-version", `'${name}' was configured with ${c.plugin} ${b.pluginVersion}; this machine has ${c.pluginVersion}`, { blockId: b.id });
}
export const blockingIssues = (issues: WorkflowIssue[]) => issues.filter(i => i.severity !== "warning");

/** Bounded preview used when a template references another block's output. */
export function preview(text: string, limit: number): string {
  if (text.length <= limit) return text;
  const head = Math.floor(limit * 0.6), tail = limit - head;
  return `${text.slice(0, head)}\n…[${text.length - limit} characters omitted; use workflow_block_output to page]…\n${text.slice(-tail)}`;
}

/** `{{input}}` and `{{blocks.ID.output}}` placeholders. Missing outputs render as empty text. */
export function renderPrompt(template: string, input: string, outputs: Map<string, string> | Record<string, string>, limits = { reference: 8000, total: 20000 }): string {
  const get = (id: string) => outputs instanceof Map ? outputs.get(id) : outputs[id];
  let budget = limits.total;
  return template.replace(/\{\{\s*(input|blocks\.([A-Za-z0-9_-]+)\.output)\s*\}\}/g, (_m, all, id) => {
    if (all === "input") return input;
    const value = get(id) ?? "";
    const text = preview(value, Math.max(200, Math.min(limits.reference, budget)));
    budget = Math.max(0, budget - text.length);
    return text;
  });
}

export const newBlockId = (def: WorkflowDefinition, type: string) => {
  // Plugin types are namespaced (`plugin.block`), but workflow block IDs deliberately are not.
  const base = (type.replace(/_/g, "-").replace(/[^A-Za-z0-9_-]+/g, "-").replace(/^-+|-+$/g, "") || "block").slice(0, 72);
  for (let i = 1; ; i++) if (!def.blocks.some(b => b.id === `${base}-${i}`)) return `${base}-${i}`;
};
export const newEdgeId = (def: WorkflowDefinition, from: string, to: string) => {
  const base = `${from}-${to}`.slice(0, 100);
  if (!def.edges.some(e => e.id === base)) return base;
  for (let i = 2; ; i++) if (!def.edges.some(e => e.id === `${base}-${i}`)) return `${base}-${i}`;
};

export const WORKFLOW_REFERENCE = String.raw`# Hato workflows: blocks and connections

Workflows are JSON graphs of blocks joined by connections. They run on the workspace
machine's daemon (hatod), so a run continues when the desktop disconnects. Saving a
workflow never starts it; the user runs it from the Workflows panel.

## Definition

~~~json
{"id":"review","name":"Review changes","blocks":[
  {"id":"start","type":"start_button","label":"Start","prompt":"Review the current changes","position":{"x":40,"y":80}},
  {"id":"status","type":"script","label":"Git status","prompt":"","command":"git status --short","position":{"x":300,"y":260}},
  {"id":"reviewer","type":"ai","label":"Reviewer","prompt":"{{input}}\nUse the status block, then report findings.","position":{"x":300,"y":80}}],
 "edges":[{"id":"e1","from":"start","to":"reviewer","type":"follow"},
  {"id":"e2","from":"reviewer","to":"status","type":"use"}]}
~~~

Keep block and connection IDs stable when editing (letters, digits, _ and -). Positions are
designer coordinates in pixels; place new blocks about 260 px apart horizontally.

## Connections

- follow (default): when the source finishes, the target runs with the source's output as input.
  Several follows from one block run in parallel. Converging follows join: the target waits for
  all active branches (join "all", default) or runs on the first one (join "any").
- use: the target becomes a tool of the source AI Agent or Chatbox, called with workflow_use_block.
- path: a named route (label). An AI Agent with paths must call workflow_choose_path before it
  finishes; only matching path connections run. Yes/No Prompts select the "yes" or "no" path.
- queue: like follow, but when the target is still busy the source's output waits in a FIFO and
  runs as soon as the target is free, one item at a time (use it after triggers, timers or loops
  that may fire faster than the target finishes). queueLimit caps waiting items per connection
  (default 100, max 10000); when full the item is rejected (an HTTP Trigger answers 503). Queue
  connections do not take part in joins.
- loop: true marks a follow/path that intentionally returns to an earlier block (bounded by
  settings.maxLoopCount, default 100).

## Templates

Prompts may contain {{input}} (the block's input) and {{blocks.ID.output}} (another block's latest
output, previewed to 8,000 characters). AI prompts without {{input}} get the input appended.

## Blocks

| type | fields | behavior |
| --- | --- | --- |
| start_button | prompt | Starts a run; its prompt becomes the input. |
| start_input | — | Starts a run with text typed by the user. |
| http_trigger | trigger {port?, path?, method?, statusCode?, responseBody?, secret?, continuous?, maxEvents?}, prompt (optional template) | Armed on workflow start on 127.0.0.1:port (0/omitted picks a free port). Fails the run on start if the port cannot be bound. Matching HTTP requests pass request JSON (or rendered prompt) to followers. |
| socket_trigger | trigger {protocol? ("tcp" \| "unix"), port?, path?, framing? ("line" \| "message" \| "eof"), responseBody?, continuous?, maxEvents?}, prompt (optional template) | Armed on workflow start on a loopback TCP port or Unix socket path. Fails the run on start if binding fails. Incoming socket messages pass to followers. |
| file_trigger | trigger {path, mode? ("auto" \| "file" \| "pipe"), framing? ("message" \| "line"), createIfMissing?, continuous?, maxEvents?}, prompt (optional template) | Armed on workflow start watching a workspace file or named pipe (FIFO). Fails the run on start if the target cannot be watched or opened. File edits or pipe writes pass to followers. |
| text_input | prompt (optional template; {{input}} is the typed text), description (hint shown by the text box), keepOpen (default true) | Available throughout a run: each text the user sends (designer/run view, or the send_text tool) passes to its follow/queue connections. With keepOpen the run stays waiting until cancelled; otherwise sending reopens a finished run. Blocks added by a hot update become available immediately. |
| ai | prompt, profileId or provider, model, reasoning, autopilot, agentFile | Background agent session. Returns its final answer. Keeps its context for later invocations in the run. |
| chatbox | prompt (session guidance), profileId, model, reasoning, autopilot | Persistent conversation the user chats with. All outgoing connections are its tools. |
| skill | description, prompt or skillId (workspace SKILL.md path) | Instructions loaded on demand by connected agents. |
| text | prompt | Returns its rendered text. |
| markdown | prompt (optional) | Renders its template or its input as a Markdown document. |
| script | command, timeoutSeconds (default 1800) | sh -lc in the workspace root. stdin and $HATO_WORKFLOW_INPUT receive the input. Non-zero exit fails. |
| run_app | command, app {name, actions} | Named long-lived app: start, status, kill, tail. Survives between runs until killed. |
| timer | seconds | Waits, then follows run with its input. As a tool it arms and returns at once; reusing it re-arms. |
| user_prompt | prompt | Asks the user; returns the typed answer. |
| yes_no_prompt | prompt | Asks the user; returns "yes" or "no". |
| meeting | description | Shared transcript: publish, tail, diff, wait, status, shake. Participant work/idle/permission/error status changes are posted automatically and wake room waiters. |
| terminal_control | — | Connected agents call workflow_use_block with action list/read/write; read/write take key, read accepts cursor, write takes text. Requests/results are logged on the block. |
| task_controls | — | Use it to give an agent Git task tools (tasks_list/create/start_agent; desktop open). |
| mcp | mcp {serverId} | Use it to attach a configured MCP server to an agent. |
| browser | browser {sessionId, name?} | Use it to let connected agents drive a Browser panel session (desktop open; the session must allow agents). Agents call the desktop browser commands with that session. |

Plugin blocks: installed plugins may add block types named "<pluginId>.<name>" (listed in the
catalog's blocks). They take config {key: value} for the plugin's settings (secret settings are
entered in the designer and never appear in the definition) and may have named routes used by path
connections. A plugin block on a machine without that plugin fails validation.

AI providers: profileId is an ACP profile id from the catalog (workflows__catalog). A block may
instead name a provider (claude, codex, gemini, …); the first enabled matching profile is used.

## Agent tools inside a run

- workflow_connections: list connected tools.
- workflow_use_block {block_id, input?, action?, lines?, timeout_seconds?}: run or control a connected block.
  AI/Chatbox actions: (omitted) run and wait, start, status, tail, steer. Run App: start, status,
  kill, tail. Triggers (http_trigger, socket_trigger, file_trigger): status, configure/arm/start
  (accepts port, path, method, status_code, response_body, secret, protocol, framing, mode,
  create_if_missing, continuous, max_events), disarm/stop/cancel, wait, fetch. Meeting: publish
  {message}, tail, diff (default), wait, status, shake {peer_block_id, message} (a specific
  nonempty message is required).
  Any data block: fetch returns output not yet fetched by this caller.
- workflow_block_output {block_id, offset?, limit?}: page through retained output.
- workflow_block_messages {block_id, count?}: recent messages of a connected agent.
- workflow_choose_path {path}: choose a route before finishing.

## Self-configuration

Use workflows__list, workflows__read, workflows__write and workflows__validate (desktop MCP) or the
configurator's workflows_* tools. Read before writing and pass the returned revision as
expected_revision (null to create). Check returned validation issues. Never start runs unasked.
`;
