// Activity sidebars: the Halo rails on both sides of the workspace (presentation in halo-rail.ts).
// Left = Workspace: project switcher, run controls, panels and the machine menu.
// Right = Assistant: new chat, recent chats, agent panels and plan usage.
// Panels come from plugin contributions; user placement (top/bottom of either side) decides which
// rail and section a panel button lands in.
//
// State read from other modules (all optional):
//   <module>.panelBadge.<panel>     positive count → orange dot + count
//   <module>.panelHidden.<panel>    true → no rail button (the panel has nothing to offer right now)
//   <module>.panelChildren.<panel>  [{ id, label, count?, selected? }] → inline navigation; clicks emit `<sidebar>.panelChild`
//   <module>.panelTasks.<panel>     [{ id, label, progress?, state? }] → progress rows
//   projects-panel.rail             projects, tasks, selection (selected via projects-panel.selectWorkspace)
//   ai.rail                         this workspace's chats (driven via ai.newChat / selectConversation / openHistory)
//   acp.limits                      Claude/Codex plan usage
//   ai-sessions.busy, persistent-agents.busy   workspaceId → working agents
//   workspace-layout.appearance / moduleUpdates
//   app-updates.status              { available, version, url } → "Update available" notice (left rail)
import type { AppModule, ModuleContext, UiColor, UiNode } from "./types";
import type { AcpSubagent, FinishedSubagents } from "./acp-subagents";
import type { WorkflowActiveRun } from "./workflows";
import { normalizeSidebarButtons, normalizeSidebarOrder, orderedSidebarItems, sidebarPanels, type SidebarButtons, type SidebarOrder } from "./sidebar-placement";
import { sidebarIcons } from "./sidebar-icons";
import { loadContributions, watchContributions, type Contributions } from "./plugins";
import { surfaceEffectsOf, type SurfaceEffects } from "./halo-glass";
import { haloIcons, haloRail, haloSlotWidth, haloUsage, type HaloChild, type HaloItem, type HaloModel, type HaloSection, type HaloTask } from "./halo-rail";

const fallbackIcon = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="4" y="4" width="16" height="16" rx="3"/></svg>`;
const CHAT_LIMIT = 6;

const initialsOf = (name: string) => name.split(/[\s/_.@-]+/).filter(Boolean).slice(0, 2).map(w => w[0]!.toUpperCase()).join("") || "H";
const sum = (v: unknown) => v && typeof v === "object" ? Object.values(v as Record<string, unknown>).reduce((n: number, c) => n + (Number.isFinite(Number(c)) ? Math.max(0, Number(c)) : 0), 0) : 0;
const statText = (s: any) => s && (s.added || s.removed) ? `+${s.added} −${s.removed}` : undefined;
const taskDot = (status: string, busy: number): UiColor => busy ? "primary" : status === "ready" ? "success" : status === "error" || status === "failed" ? "danger" : "warning";

export function activitySidebar(id: string, side: "left" | "right"): AppModule {
  let visible: Record<string, boolean> = {};
  let choices: SidebarButtons = {};
  let order: SidebarOrder = {};
  let contributions: Contributions | null = null;
  let stop: (() => void) | null = null;
  const stops: (() => void)[] = [];
  const badges: Record<string, unknown> = {};
  const children: Record<string, unknown> = {};
  const tasks: Record<string, unknown> = {};
  const hidden: Record<string, unknown> = {};
  const panelStops = new Map<string, () => void>();
  const syncPanels = (ctx: ModuleContext) => {
    const panels = Object.values(contributions?.panels || {});
    const wanted = new Set(panels.map(p => p.id));
    for (const [pid, stopIt] of panelStops) if (!wanted.has(pid)) { stopIt(); panelStops.delete(pid); delete badges[pid]; delete children[pid]; delete tasks[pid]; delete hidden[pid]; }
    for (const panel of panels) if (!panelStops.has(panel.id)) {
      const watches = ([["panelBadge", badges], ["panelChildren", children], ["panelTasks", tasks], ["panelHidden", hidden]] as const).map(([kind, into]) => {
        const key = `${panel.module}.${kind}.${panel.id}`;
        into[panel.id] = ctx.state.get(key);
        return ctx.state.watch(key, value => { into[panel.id] = value; ctx.ui.invalidate(); });
      });
      panelStops.set(panel.id, () => watches.forEach(w => typeof w === "function" && w()));
    }
  };

  let theme = "ember";
  let colorMode = "system";
  let effects: SurfaceEffects = "reduced";
  let focusMode = false;
  let expanded = false;
  let query = "";
  let focused: string | null = null;
  let accountOpen = false;
  const open: Record<string, boolean> = {};
  let ws: any = null;
  let limits: any = null;
  let busyAi: unknown = null;
  let busyAgents: unknown = null;
  let projects: { selected: string | null; activeGroup?: string; groups?: { id: string; name: string; projectIds: string[] }[]; projects: any[] } | null = null;
  let workingChats: any[] | null = null;
  let workingAgents: any[] | null = null;
  /** Open workflow runs from the daemons (`persistent-agents.workflows`). */
  let workflowRuns: WorkflowActiveRun[] | null = null;
  /** conversationId → { percent, note } from chats' report_progress calls. */
  let chatProgress: Record<string, any> | null = null;
  let chats: any = null;
  let updates = 0;
  let appUpdate: { version: string; prerelease: boolean } | null = null;
  let error: string | null = null;
  const busyCount = () => sum(busyAi) + sum(busyAgents);
  const publishWidth = (ctx: ModuleContext) => { ctx.state.set(`${id}.preferredWidth`, haloSlotWidth(side, expanded, focusMode)); ctx.state.set(`${id}.expanded`, expanded); };
  const enabled = (module: string) => !!contributions && (Object.values(contributions.panels).some(p => p.module === module) || (contributions.barItems || []).some(b => b.module === module));

  /** Finished tasks linger briefly as "Done" before collapsing away. */
  const finished = new Map<string, { task: HaloTask; until: number }>();
  let lastTasks: Record<string, HaloTask[]> = {};
  const asChildren = (v: unknown): { id: string; label: string; count?: number; selected?: boolean }[] => Array.isArray(v) ? v.filter((c: any) => c && typeof c.id === "string" && typeof c.label === "string").slice(0, 50).map((c: any) => ({ id: c.id, label: c.label, selected: c.selected === true, ...(Number.isFinite(c.count) ? { count: c.count } : {}) })) : [];
  const asTasks = (v: unknown): HaloTask[] => Array.isArray(v) ? v.filter((t: any) => t && typeof t.id === "string" && typeof t.label === "string").slice(0, 5)
    .map((t: any) => ({ id: t.id, label: t.label, progress: Number.isFinite(t.progress) ? t.progress : null, state: t.state === "done" || t.state === "error" ? t.state : "running" })) : [];
  const tasksFor = (ctx: ModuleContext, panel: string): HaloTask[] => {
    const live = asTasks(tasks[panel]);
    const now = Date.now();
    for (const t of lastTasks[panel] || []) if (t.state === "running" && !live.some(l => l.id === t.id) && !finished.has(`${panel}:${t.id}`)) {
      finished.set(`${panel}:${t.id}`, { task: { ...t, state: "done", progress: 1 }, until: now + 1600 });
      setTimeout(() => ctx.ui.invalidate(), 1650);
    }
    lastTasks[panel] = live;
    const lingering = [...finished].filter(([k, f]) => k.startsWith(`${panel}:`) && (f.until > now || (finished.delete(k), false))).map(([, f]) => f.task);
    return [...live, ...lingering.filter(t => !live.some(l => l.id === t.id))];
  };

  const buttons = () => contributions ? sidebarPanels(contributions, choices, side) : [];
  const panelItems = (ctx: ModuleContext, pos: string, skip: string[] = []): HaloItem[] => {
    if (!contributions) return [];
    const panels = buttons();
    const q = query.trim().toLowerCase();
    return orderedSidebarItems(contributions, choices, order, pos).flatMap((pid): HaloItem[] => {
      if (pid.startsWith("@spacer:") || skip.includes(pid)) return [];
      const panel = panels.find(p => p.id === pid); if (!panel || hidden[pid] === true) return [];
      const title = panel.activity?.title || panel.title;
      if (q && !title.toLowerCase().includes(q)) return [];
      const count = badges[panel.id];
      const kids = asChildren(children[panel.id]);
      const navigation = Array.isArray(children[panel.id]);
      return [{
        id: panel.id, title, action: "toggle", value: panel.id, groupAction: "toggle", active: navigation ? !!open[panel.id] : !!visible[panel.id],
        iconSvg: panel.activity?.iconSvg || (panel.activity?.icon && (sidebarIcons as Record<string, string>)[panel.activity.icon]) || fallbackIcon,
        badge: typeof count === "number" && Number.isFinite(count) && count > 0 ? Math.floor(count) : undefined,
        children: kids.map((c): HaloChild => ({ id: c.id, label: c.label, selected: c.selected, detail: c.count != null ? String(c.count) : undefined, action: "child", value: { panel: panel.id, child: c.id } })),
        open: !!open[panel.id], expandable: navigation, tasks: tasksFor(ctx, panel.id),
        tooltip: `${navigation ? open[panel.id] ? "Collapse" : "Expand" : visible[panel.id] && !panel.pinned ? "Hide" : "Show"} ${title}`,
      }];
    });
  };

  const projectsSection = (): HaloSection | null => {
    if (!projects) return null;
    const q = query.trim().toLowerCase();
    const sel = projects.selected;
    const all = projects.projects;
    const match = (p: any) => !q || String(p.name).toLowerCase().includes(q) || p.tasks.some((t: any) => `${t.name} ${t.branch}`.toLowerCase().includes(q));
    const isActive = (p: any) => p.id === sel || p.tasks.some((t: any) => t.id === sel);
    const groups = projects.groups || [];
    const group = groups.find(g => g.id === projects!.activeGroup);
    const inGroup = (p: any) => !group || group.projectIds.includes(p.projectId);
    const list = all.filter(p => match(p) && (!!q || inGroup(p)));
    const items: HaloItem[] = list.map((p): HaloItem => {
      const busy = p.busy + p.tasks.reduce((n: number, t: any) => n + t.busy, 0);
      const tasksShown = q ? p.tasks.filter((t: any) => `${t.name} ${t.branch}`.toLowerCase().includes(q) || String(p.name).toLowerCase().includes(q)) : p.tasks;
      return {
        id: `project:${p.id}`, title: p.name, tile: String(p.name || "?")[0]!.toUpperCase(), action: "workspace", value: p.id, groupAction: "group",
        active: isActive(p), busy: busy > 0,
        detail: p.needsPassword ? "Connect" : p.offline ? "Offline" : busy ? `AI working${busy > 1 ? ` · ${busy}` : ""}` : statText(p.stats) || (p.kind === "local" ? undefined : p.kind === "cloud" ? "Cloud" : "Remote"),
        tooltip: `${p.name}${p.tasks.length ? ` · ${p.tasks.length} task${p.tasks.length === 1 ? "" : "s"}` : ""}`,
        children: tasksShown.map((t: any): HaloChild => ({ id: t.id, label: t.name, detail: statText(t.stats), selected: t.id === sel, busy: t.busy > 0,
          dot: taskDot(t.status, t.busy), action: "workspace", value: t.id })),
        open: !!q || (open[`project:${p.id}`] ?? isActive(p)),
      };
    });
    // The whole list, in its own scroll area so panels stay in view below it.
    return { key: "projects", title: "Projects", items, add: { action: "toggleProjectPanel", iconSvg: haloIcons.chevron, tooltip: visible.projects ? "Hide Projects panel" : "Show Projects panel" }, collapsed: "active", maxHeight: 260,
      tabs: groups.length && !q ? { action: "selectGroup", active: group ? group.id : "all", items: [{ id: "all", label: "All", count: all.length }, ...groups.map(g => ({ id: g.id, label: g.name, count: g.projectIds.length }))] } : undefined };
  };

  const chatsSection = (): HaloSection | null => {
    if (!chats || chats.workspaceId !== ws?.id) return null;
    const q = query.trim().toLowerCase();
    const list = (chats.conversations || []).filter((c: any) => !q || `${c.title} ${c.provider}`.toLowerCase().includes(q)).slice(0, CHAT_LIMIT);
    const items: HaloItem[] = list.map((c: any): HaloItem => ({
      id: `chat:${c.id}`, title: c.title, detail: c.provider, iconSvg: haloIcons.chat, action: "chat", value: c.id,
      active: c.id === chats.activeId && !!visible.ai, busy: c.status === "busy" || c.status === "waiting",
    }));
    if ((chats.conversations || []).length > list.length || list.length) items.push({ id: "chats-all", title: "All chats…", iconSvg: haloIcons.history, action: "history", value: null });
    return { key: "chats", title: "Chats", items, collapsed: "none" };
  };

  /** Where an agent runs, as "Project" or "Project / task". */
  const placeName = (workspaceId: string) => {
    for (const p of projects?.projects || []) {
      if (p.id === workspaceId) return p.name;
      const t = p.tasks.find((t: any) => t.id === workspaceId); if (t) return `${p.name} / ${t.name}`;
    }
    return workspaceId === ws?.id ? ws?.name : undefined;
  };
  /** Working agents across all projects; one place (the Assistant rail). Falls back to a count
   *  when the services publish only `*.busy` maps. */
  /** Finished agents stay "Done" until opened; their finished subagents linger briefly, then clear. */
  const finishedRows = new Map<string, HaloTask>();
  let lastRunning = new Map<string, HaloTask>();
  const FINISHED_LIMIT = 6;
  const workOpen: Record<string, boolean> = {};
  /** Row id → final children of roots that just finished (`*.finished`). */
  const finalChildren = new Map<string, AcpSubagent[]>();
  const setFinal = (prefix: string, v: unknown) => {
    for (const key of [...finalChildren.keys()]) if (key.startsWith(prefix)) finalChildren.delete(key);
    if (Array.isArray(v)) for (const e of v as FinishedSubagents[]) if (e && typeof e.id === "string" && Array.isArray(e.children)) finalChildren.set(prefix + e.id, e.children);
  };
  const workExpires = new Map<string, number>();
  /** Workflow row id → its agent rows, including ones that just finished their turn. */
  const workflowChildren = new Map<string, Map<string, HaloTask>>();
  /** Workflow rows whose run just closed, shown as "Ended" until `until`. */
  const endedRuns = new Map<string, { task: HaloTask; until: number }>();
  /** Finished rows already shown and cleared; they stay hidden until they run again. */
  const workGone = new Set<string>();
  /** Subagent rows seen running in this rail; only those may show an "Unknown" ending. */
  const workSeenActive = new Set<string>();
  const WORK_LINGER_MS = 1600;
  let workTimer: ReturnType<typeof setTimeout> | null = null;
  const visibleWork = (ctx: ModuleContext, tasks: HaloTask[]): HaloTask[] => {
    const now = Date.now(), seen = new Set<string>();
    const visit = (task: HaloTask): HaloTask[] => {
      seen.add(task.id);
      const children = (task.children || []).flatMap(visit);
      const active = task.state === "running" || task.state === "waiting";
      // Top-level agents stay "Done" until opened; only subagent rows clear themselves.
      if (!task.id.includes(":child:")) return [{ ...task, children }];
      if (active) { workExpires.delete(task.id); workGone.delete(task.id); workSeenActive.add(task.id); }
      // Reconnects and history loads reset old subagents to "unknown": never flash ones we didn't see run.
      else if (task.state === "unknown" && !workSeenActive.has(task.id) && !workExpires.has(task.id)) workGone.add(task.id);
      else if (!workGone.has(task.id) && !workExpires.has(task.id)) workExpires.set(task.id, now + WORK_LINGER_MS);
      if (!active && (workGone.has(task.id) || workExpires.get(task.id)! <= now) && !children.length) {
        // Remember the dismissal so a parent's next turn doesn't flash its old finished children.
        workExpires.delete(task.id);
        workGone.add(task.id);
        if (workGone.size > 500) workGone.delete(workGone.values().next().value!);
        workSeenActive.delete(task.id);
        finishedRows.delete(task.id);
        delete workOpen[task.id];
        return [];
      }
      return [{ ...task, children }];
    };
    const visible = tasks.flatMap(visit);
    for (const key of workExpires.keys()) if (!seen.has(key)) workExpires.delete(key);
    // One invalidation at the next expiry, including when no provider events arrive.
    if (workTimer !== null) clearTimeout(workTimer);
    const next = Math.min(...[...workExpires.values()].filter(at => at > now));
    workTimer = Number.isFinite(next) ? setTimeout(() => { workTimer = null; ctx.ui.invalidate(); }, next - now) : null;
    return visible;
  };
  const finishedChildren = (children?: HaloTask[]): HaloTask[] | undefined => children?.map(c => ({ ...c,
    ...(c.state === "running" || c.state === "waiting" ? { state: "unknown" as const, progress: null } : {}), children: finishedChildren(c.children),
  }));
  const currentDisclosure = (task: HaloTask): HaloTask => ({ ...task, open: workOpen[task.id] !== false, children: task.children?.map(currentDisclosure) });
  const withChildren = (task: HaloTask, children?: AcpSubagent[]): HaloTask => {
    if (!children?.length) return task;
    const entries = children.slice(0, 200), ids = new Set(entries.map(c => c.id));
    const build = (child: AcpSubagent, seen: Set<string>): HaloTask => {
      const next = new Set(seen).add(child.id), key = `${task.id}:child:${child.id}`;
      return {
        id: key, label: child.title || child.sessionTitle || "Subagent", detail: child.progress?.note || child.activity || child.description,
        state: child.state === "idle" ? child.stopReason === "error" ? "error" : child.stopReason === "end_turn" ? "done" : "idle" : child.state === "requires_action" ? "waiting" : child.state,
        statusLabel: child.stopReason === "cancelled" ? "Cancelled" : undefined,
        progress: child.progress ? child.progress.percent / 100 : null, iconSvg: sidebarIcons.bot,
        action: task.action, value: task.value, tooltip: child.description || "Open the parent agent",
        children: entries.filter(c => c.parentId === child.id && !next.has(c.id)).map(c => build(c, next)),
        open: workOpen[key] !== false, toggleAction: "toggleWork",
      };
    };
    return { ...task, children: entries.filter(c => !ids.has(c.parentId)).map(c => build(c, new Set())), open: workOpen[task.id] !== false, toggleAction: "toggleWork" };
  };
  const workingSection = (ctx: ModuleContext): HaloSection | null => {
    const count = busyCount();
    const running: HaloTask[] = [];
    if (workingChats || workingAgents || workflowRuns) {
      const fraction = (p: any) => p && Number.isFinite(p.percent) ? Math.max(0, Math.min(100, p.percent)) / 100 : null;
      const where = (p: any, place?: string) => [p?.note, place].filter(Boolean).join(" · ") || undefined;
      for (const c of workingChats || []) running.push(withChildren({ id: `chat:${c.id}`, label: c.title || "Chat", detail: where(chatProgress?.[c.id], placeName(c.workspaceId)), iconSvg: haloIcons.chat,
        progress: fraction(chatProgress?.[c.id]), state: "running",
        action: "openAgent", value: { kind: "chat", id: c.id, workspaceId: c.workspaceId }, tooltip: "Open this chat and its project" }, c.children));
      const agentProgress = (a: any) => {
        // Desktop tools bind persistent sessions by the same ID as their workspace endpoint.
        const desktop = chatProgress?.[a.id];
        return desktop && (!a.progress || Number(desktop.at) >= Number(a.progress.at || 0)) ? desktop : a.progress;
      };
      /** Workflow agents are named "Workflow · Block"; the run groups them under one workflow row. */
      const split = (name: string) => { const i = name.indexOf(" · "); return i > 0 ? [name.slice(0, i), name.slice(i + 3)] : [name, name]; };
      const groups = new Map<string, any[]>();
      for (const a of workingAgents || []) {
        if (a.workflow?.runId) { const g = groups.get(a.workflow.runId) || []; g.push(a); groups.set(a.workflow.runId, g); continue; }
        const progress = agentProgress(a);
        running.push(withChildren({ id: `agent:${a.id}`, label: a.name || "Background agent",
          detail: where(progress, placeName(a.workspaceId)), progress: fraction(progress), state: "running", iconSvg: sidebarIcons.bot,
          action: "openAgent", value: { kind: "agent", id: a.id, workspaceId: a.workspaceId, workflow: null }, tooltip: "Open this agent and its project" }, a.children));
      }
      const runs = new Map((workflowRuns || []).map(r => [r.runId, r]));
      for (const runId of new Set([...runs.keys(), ...groups.keys()])) {
        const agents = groups.get(runId) || [], run = runs.get(runId), first = agents[0];
        const groupId = `workflow:${runId}`, workspaceId: string = run?.workspaceId || first.workspaceId;
        const workflow = first?.workflow || { workflowId: run!.workflowId, runId };
        const agentRows = agents.map((a): HaloTask => {
          const progress = agentProgress(a), [, block] = split(String(a.name || "Workflow agent"));
          return withChildren({ id: `${groupId}:child:agent:${a.id}`, label: block, detail: progress?.note || (a.status === "waiting" ? "Waiting for approval" : undefined),
            progress: fraction(progress), state: a.status === "waiting" ? "waiting" : "running", iconSvg: sidebarIcons.bot,
            action: "openAgent", value: { kind: "workflow", id: a.id, workspaceId: a.workspaceId, workflow: a.workflow }, tooltip: "Open this workflow agent" }, a.children);
        });
        // Questions and approvals waiting on the user, shown until answered.
        const attention = run?.attention || [];
        const askRows = attention.map((q): HaloTask => ({ id: `${groupId}:child:ask:${q.blockId}`, label: q.label, detail: q.text,
          state: "waiting", statusLabel: q.kind === "permission" ? "Approve" : "Answer", iconSvg: sidebarIcons.workflow,
          action: "openAgent", value: { kind: "workflow", id: runId, workspaceId, workflow }, tooltip: q.kind === "permission" ? "Open the run to review this permission" : "Open the run to answer" }));
        const live = [...askRows, ...agentRows];
        // Agents that finished their turn while the run goes on show "done" briefly, then clear.
        const liveIds = new Set(live.map(t => t.id));
        const before = workflowChildren.get(groupId) || new Map<string, HaloTask>();
        for (const [id, t] of before) if (!liveIds.has(id) && t.state !== "done") before.set(id, { ...t, state: "done", progress: 1, detail: undefined, statusLabel: id.includes(":child:ask:") ? "Answered" : undefined, children: finishedChildren(t.children) });
        for (const t of live) before.set(t.id, t);
        for (const id of [...before.keys()]) if (workGone.has(id) && !liveIds.has(id)) before.delete(id);
        workflowChildren.set(groupId, before);
        const workflowName = run?.name || split(String(first.name || "Workflow"))[0];
        const n = (k: number, one: string, many = `${one}s`) => `${k} ${k === 1 ? one : many}`;
        const doing = attention.length ? n(attention.length, attention.some(q => q.kind === "question") ? "question" : "approval") + " waiting"
          : agents.length ? `${n(agents.length, "agent")} working`
          : run?.running ? `${n(run.running, "block")} running`
          : run?.armed ? `Listening · ${n(run.armed, "trigger")}`
          : run?.inputs ? "Waiting for text" : "Running";
        running.push({ id: groupId, label: workflowName, iconSvg: sidebarIcons.workflow, progress: null,
          // Only real work spins: a run that just listens for triggers or text sits idle.
          ...(attention.length ? { state: "waiting" as const, statusLabel: "Needs you" }
            : agents.length || run?.running ? { state: "running" as const }
            : { state: "idle" as const, statusLabel: run?.armed ? "Listening" : run?.inputs ? "Ready" : "Idle" }),
          detail: [doing, placeName(workspaceId)].filter(Boolean).join(" · "),
          action: "openAgent", value: { kind: "workflow", id: first?.id || runId, workspaceId, workflow }, tooltip: "Open this workflow run",
          children: [...before.values()], open: workOpen[groupId] !== false, toggleAction: "toggleWork" });
      }
      for (const id of [...workflowChildren.keys()]) { const runId = id.slice("workflow:".length); if (!groups.has(runId) && !runs.has(runId)) workflowChildren.delete(id); }
      // An agent that left the working lists finished its turn: briefly show its result.
      const now = new Map(running.map(t => [t.id, t]));
      for (const [id, t] of lastRunning) if (!now.has(id)) {
        finishedRows.delete(id);
        // A workflow run that closed (finished or cancelled) shows "Ended" briefly, then clears.
        if (id.startsWith("workflow:")) {
          endedRuns.set(id, { task: { ...t, children: undefined, state: "done", statusLabel: "Ended", progress: 1, detail: placeName((t.value as any)?.workspaceId) }, until: Date.now() + WORK_LINGER_MS });
          setTimeout(() => ctx.ui.invalidate(), WORK_LINGER_MS + 50);
          continue;
        }
        finishedRows.set(id, { ...t, children: finishedChildren(t.children), state: "done", progress: 1, detail: (t.value as any)?.workspaceId ? placeName((t.value as any).workspaceId) : undefined,
          value: { ...(t.value as any), dismiss: id }, tooltip: "Finished · open it to dismiss" });
      }
      for (const id of now.keys()) { finishedRows.delete(id); endedRuns.delete(id); } // running again
      // Prefer the publishers' final child states over the last (possibly stale) running snapshot.
      for (const [id, row] of finishedRows) {
        const final = finalChildren.get(id);
        if (final) finishedRows.set(id, { ...row, children: finishedChildren(withChildren({ ...row, children: undefined }, final).children) });
      }
      while (finishedRows.size > FINISHED_LIMIT) finishedRows.delete(finishedRows.keys().next().value!);
      lastRunning = now;
    } else if (count) running.push({ id: "agents-working", label: `${count} agent${count === 1 ? "" : "s"} working`, iconSvg: sidebarIcons.bot, progress: null, state: "running" });
    for (const [id, e] of endedRuns) if (e.until <= Date.now()) endedRuns.delete(id);
    const done = [...[...endedRuns.values()].map(e => e.task), ...[...finishedRows.values()].reverse().map(currentDisclosure)];
    const tasks = visibleWork(ctx, [...running, ...done]);
    if (!tasks.length) return null;
    const title = running.length ? `Working · ${Math.max(count, running.length)}` : "Finished";
    return { key: "working", title, items: [], tasks: tasks.slice(0, 10), collapsed: "none" };
  };

  const model = (ctx: ModuleContext): HaloModel => {
    const usage = haloUsage(limits);
    if (side === "left") {
      const machine = !ws ? "No project" : ws.location === "ssh" ? (ws.ssh?.host || "SSH") : ws.location === "cloud" ? "Cloud" : "This computer";
      const sections = [projectsSection(),
        { key: "menu", title: "Panels", items: panelItems(ctx, "left-top", ["projects"]) },
        { key: "tools", title: "Tools", items: panelItems(ctx, "left-bottom", ["projects"]) },
      ].filter(Boolean) as HaloSection[];
      return {
        side, expanded, focused, sections, busy: busyCount(), usage: [],
        // Run controls sit at the bottom: a picker + buttons expanded, stacked ▶/■ collapsed (run-bar reads `${id}.expanded`).
        dock: enabled("run-bar") && ws ? { type: "slot", key: "run-bar", module: "run-bar", height: expanded ? 62 : 56, ...(expanded ? { grow: true } : { width: 34 }) } as UiNode : undefined,
        header: { title: ws?.name || "Hato", subtitle: ws ? undefined : "Select a project", logo: true,
          embed: enabled("git-branch") && ws ? { type: "slot", key: "git-branch", module: "git-branch", height: 28 } as UiNode : undefined },
        search: { placeholder: "Search…", query },
        notices: appUpdate ? [{ key: "app-update", label: "Update available", detail: appUpdate.version, iconSvg: haloIcons.update, action: "open", value: "appUpdate",
          tooltip: `Hato ${appUpdate.version}${appUpdate.prerelease ? " (prerelease)" : ""} is available · Open the release page` }] : undefined,
        account: {
          initials: initialsOf(machine), name: machine, detail: error || (updates ? `${updates} module update${updates === 1 ? "" : "s"}` : ws ? (ws.location === "local" ? "Local workspace" : ws.machineId) : "Hato"),
          badge: updates || undefined, open: accountOpen, darkMode: colorMode !== "light",
          menu: [
            { key: "settings", label: "Settings", iconSvg: haloIcons.settings, action: "open", value: "settings" },
            { key: "plugins", label: "Plugins", iconSvg: haloIcons.plug, action: "open", value: "plugins" },
            { key: "modules", label: "Modules", iconSvg: haloIcons.modules, action: "open", value: "modules", badge: updates ? String(updates) : undefined },
            { key: "layout", label: "Layout", iconSvg: haloIcons.layout, action: "open", value: "layout" },
          ],
          status: [
            { type: "approvalPanel", key: "approvals" } as UiNode,
            ...(enabled("language-status") ? [{ type: "slot", key: "languages", module: "language-status", height: 24 } as UiNode] : []),
          ],
        },
      };
    }
    const chatsSec = chatsSection();
    const workingSec = workingSection(ctx);
    return {
      side, expanded, focused, busy: busyCount(), usage,
      header: { title: "Assistant", subtitle: chats?.conversations?.length ? `${chats.conversations.length} chat${chats.conversations.length === 1 ? "" : "s"} in ${ws?.name || "this project"}` : ws?.name },
      primary: ws ? { label: "New chat", iconSvg: haloIcons.plus, action: "newChat", tooltip: "Start a new chat in this project" } : undefined,
      search: expanded ? { placeholder: "Search…", query } : undefined,
      sections: [
        ...(workingSec ? [workingSec] : []),
        ...(chatsSec ? [chatsSec] : []),
        { key: "agents", title: "Panels", items: panelItems(ctx, "right-top") },
        { key: "more", title: "Tools", items: panelItems(ctx, "right-bottom") },
      ],
    };
  };

  const togglePanel = (ctx: ModuleContext, pid: string) => { if (!visible[pid]) focused = pid; ctx.events.emit(`${id}.togglePanel`, { id: pid }); };
  const showPanel = (ctx: ModuleContext, pid: string) => { if (!visible[pid]) togglePanel(ctx, pid); else focused = pid; };
  const watch = (ctx: ModuleContext, key: string, fn: (v: any) => void) => { fn(ctx.state.get(key)); const s = ctx.state.watch(key, (v: any) => { fn(v); ctx.ui.invalidate(); }); if (typeof s === "function") stops.push(s); };
  const setExpanded = (ctx: ModuleContext, value: boolean) => {
    expanded = value; accountOpen = false; if (!expanded) query = "";
    publishWidth(ctx); ctx.ui.invalidate();
    ctx.events.emit(`${id}.expanded`, { expanded });
  };
  /** Rails hold no call grants: every cross-module action is an event on the rail's own topic
   *  prefix, handled by the module that owns it (workspace-layout, projects-panel, ai, usage meters). */
  const request = (ctx: ModuleContext, name: string, payload: Record<string, unknown> = {}) => ctx.events.emit(`${id}.${name}`, payload);

  const mod: AppModule = {
    id, moduleApiVersion: 1,
    async activate(ctx: ModuleContext) {
      watch(ctx, "workspace-layout.sidebarOrder", v => { order = normalizeSidebarOrder(v); });
      watch(ctx, "workspace-layout.sidebarButtons", v => { choices = normalizeSidebarButtons(v); });
      visible = ctx.state.get("workspace-layout.panels") || {};
      const s = ctx.state.watch("workspace-layout.panels", (value: any) => {
        const next = value || {};
        // The indicator follows the most recently opened panel on this rail.
        const opened = Object.keys(next).find(k => next[k] && !visible[k] && buttons().some(p => p.id === k));
        if (opened) focused = opened;
        visible = next; ctx.ui.invalidate();
      });
      if (typeof s === "function") stops.push(s);
      watch(ctx, "workspace-layout.appearance", v => { theme = typeof v?.theme === "string" ? v.theme : "ember"; colorMode = typeof v?.mode === "string" ? v.mode : "system"; effects = surfaceEffectsOf(v?.effects);
        if ((v?.focusMode === true) !== focusMode) { focusMode = !focusMode; publishWidth(ctx); } });
      watch(ctx, "workspace-layout.moduleUpdates", v => { updates = Number(v) > 0 ? Number(v) : 0; });
      if (side === "left") watch(ctx, "app-updates.status", v => { appUpdate = v?.available === true && typeof v.version === "string" ? { version: v.version, prerelease: v.prerelease === true } : null; });
      watch(ctx, "workspace.selected", v => { ws = v; });
      watch(ctx, "acp.limits", v => { limits = v; });
      watch(ctx, "ai-sessions.busy", v => { busyAi = v; });
      watch(ctx, "persistent-agents.busy", v => { busyAgents = v; });
      watch(ctx, "projects-panel.rail", v => { projects = v && Array.isArray(v.projects) ? v : null; });
      watch(ctx, "ai.rail", v => { chats = v && Array.isArray(v.conversations) ? v : null; });
      watch(ctx, "ai-sessions.working", v => { workingChats = Array.isArray(v) ? v : null; });
      watch(ctx, "persistent-agents.working", v => { workingAgents = Array.isArray(v) ? v : null; });
      watch(ctx, "persistent-agents.workflows", v => { workflowRuns = Array.isArray(v) ? v.filter((r: any) => r && typeof r.runId === "string" && typeof r.workspaceId === "string") : null; });
      watch(ctx, "ai-sessions.finished", v => setFinal("chat:", v));
      watch(ctx, "persistent-agents.finished", v => setFinal("agent:", v));
      // Chats report through the report_progress tool (internal-mcp) or, without Hato's tools, reply
      // markers (ai-sessions); the newest report wins.
      let viaTool: Record<string, any> = {}, viaMarker: Record<string, any> = {};
      const merge = () => {
        const out: Record<string, any> = { ...viaMarker };
        for (const [id, p] of Object.entries(viaTool)) if (!out[id] || Number(p?.at) >= Number(out[id]?.at)) out[id] = p;
        chatProgress = out;
      };
      watch(ctx, "internal-mcp.progress", v => { viaTool = v && typeof v === "object" ? v : {}; merge(); });
      watch(ctx, "ai-sessions.progress", v => { viaMarker = v && typeof v === "object" ? v : {}; merge(); });
      // workspace-layout persists rail expansion and publishes it here.
      watch(ctx, "workspace-layout.railExpanded", v => { const next = v?.[id] === true; if (next !== expanded) { expanded = next; if (!expanded) query = ""; } });
      publishWidth(ctx);
      const s2 = ctx.state.watch("workspace-layout.railExpanded", () => publishWidth(ctx)); if (typeof s2 === "function") stops.push(s2);
      try { contributions = await loadContributions(ctx); } catch (e) { ctx.log.warn("plugins.list failed", String(e)); }
      syncPanels(ctx);
      stop = watchContributions(ctx, (c) => { contributions = c; syncPanels(ctx); ctx.ui.invalidate(); });
    },
    methods: {
      /** Expand or collapse this rail. */
      setExpanded: (ctx: ModuleContext, a: any) => { setExpanded(ctx, a?.expanded === true); return { expanded }; },
    },
    deactivate() { if (workTimer !== null) clearTimeout(workTimer); workTimer = null; stop?.(); stops.splice(0).forEach(s => s()); for (const s of panelStops.values()) s(); panelStops.clear(); },
    render(ctx: ModuleContext): UiNode {
      const m = model(ctx);
      if (!focused || (!visible[focused] && !open[focused])) focused = m.sections.flatMap(s => s.items).find(i => i.active && !i.id.includes(":"))?.id || null;
      m.focused = focused;
      m.effects = effects;
      m.focusMode = focusMode;
      return haloRail(m);
    },
    async onEvent(ctx, ev) {
      const v: any = ev.value;
      switch (ev.action) {
        case "toggleWork": if (typeof v === "string") { workOpen[v] = workOpen[v] === false; ctx.ui.invalidate(); } break;
        case "toggle":
          if (!buttons().some((panel) => panel.id === v)) break;
          if (Array.isArray(children[v])) {
            open[v] = !expanded || !open[v];
            if (open[v]) focused = v;
            if (!expanded) setExpanded(ctx, true);
            ctx.ui.invalidate();
          } else togglePanel(ctx, v);
          break;
        case "group": open[v] = !(open[v] ?? (typeof v === "string" && v.startsWith("project:") && projects?.projects.some(p => `project:${p.id}` === v && (p.id === projects!.selected || p.tasks.some((t: any) => t.id === projects!.selected))))); ctx.ui.invalidate(); break;
        case "child": if (v && typeof v.panel === "string") ctx.events.emit(`${id}.panelChild`, { panel: v.panel, child: v.child }); break;
        case "expand": setExpanded(ctx, v === true); break;
        case "query": query = typeof v === "string" ? v : ""; ctx.ui.invalidate(); break;
        case "queryClear": query = ""; ctx.ui.invalidate(); break;
        case "querySubmit": {
          const first = model(ctx).sections.flatMap(s => s.items)[0];
          query = "";
          if (first) await mod.onEvent!(ctx, { action: first.action, value: first.value } as any);
          ctx.ui.invalidate(); break;
        }
        case "workspace": if (typeof v === "string") request(ctx, "selectWorkspace", { workspaceId: v }); break;
        case "addProject": showPanel(ctx, "projects"); request(ctx, "addProject"); break;
        case "toggleProjectPanel": togglePanel(ctx, "projects"); ctx.ui.invalidate(); break;
        case "openPanel": if (typeof v === "string") showPanel(ctx, v); ctx.ui.invalidate(); break;
        case "newChat": showPanel(ctx, "ai"); request(ctx, "newChat"); break;
        case "chat": showPanel(ctx, "ai"); request(ctx, "selectConversation", { id: v }); break;
        case "history": showPanel(ctx, "ai"); request(ctx, "openHistory"); break;
        case "selectGroup": if (typeof v === "string") request(ctx, "selectGroup", { id: v }); break;
        case "openAgent":
          if (typeof v?.dismiss === "string") { finishedRows.delete(v.dismiss); ctx.ui.invalidate(); }
          if (v && typeof v.workspaceId === "string") {
            showPanel(ctx, v.kind === "workflow" ? "workflows" : "ai");
            request(ctx, "openAgent", { kind: v.kind, id: v.id, workspaceId: v.workspaceId, workflow: v.workflow ?? null });
          }
          break;
        case "usage": if (typeof v === "string") request(ctx, "refreshUsage", { provider: v }); break;
        case "account": accountOpen = v === true; ctx.ui.invalidate(); break;
        case "open":
          accountOpen = false; ctx.ui.invalidate();
          if (typeof v === "string") request(ctx, "open", { target: v });
          break;
        case "focusMode": request(ctx, "appearance", { focusMode: v === true }); break;
        case "darkMode": request(ctx, "appearance", { mode: v === true ? "dark" : "light" }); break;
      }
    },
  };
  return mod;
}
