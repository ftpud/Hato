// Shared between git-panel and viewer: viewer tabs for diffs are stored as prefixed preview paths.
// Also the per-machine Git arguments and the install hint the Git services share.
import type { MachineOs } from "./platform";

export const DIFF_TAB_PREFIX = "git-diff:";
const TASK_DIFF_TAB_PREFIX = "git-task-diff:";
export const diffTab = (path: string) => DIFF_TAB_PREFIX + path;
export const taskDiffTab = (path: string) => TASK_DIFF_TAB_PREFIX + path;
export const isTaskDiffTab = (tab: string) => tab.startsWith(TASK_DIFF_TAB_PREFIX);
/** The file path of a diff tab, or null for an ordinary file tab. */
export const diffTabPath = (tab: string | null | undefined) => {
  if (tab?.startsWith(DIFF_TAB_PREFIX)) return tab.slice(DIFF_TAB_PREFIX.length);
  if (tab?.startsWith(TASK_DIFF_TAB_PREFIX)) return tab.slice(TASK_DIFF_TAB_PREFIX.length);
  return null;
};

/** Arguments every Git call on a machine starts with: Windows checkouts and worktrees (deep under
 *  the app data folder) need paths past 260 characters, which Git for Windows only allows when asked. */
export const gitPlatformArgs = (os: MachineOs): string[] => os === "windows" ? ["-c", "core.longpaths=true"] : [];

/** How to install Git on a machine where it could not be started. */
export function gitInstallHint(os: MachineOs): string {
  return os === "windows"
    ? "Git is not installed on this computer. Install Git for Windows (https://git-scm.com/download/win, or `winget install --id Git.Git -e`), then reopen the project."
    : os === "macos"
      ? "Git is not installed on this machine. Install it with `xcode-select --install` or Homebrew (`brew install git`), then reopen the project."
      : "Git is not installed on this machine. Install the `git` package with the system package manager, then reopen the project.";
}

/** `error` from starting Git, replaced by an install hint when the program was missing (`ENOENT`). */
export function gitStartError(error: unknown, os: MachineOs): unknown {
  if ((error as { code?: string } | null)?.code !== "ENOENT") return error;
  return Object.assign(new Error(gitInstallHint(os)), { code: "ENOENT", gitMissing: true });
}
