import type { ModuleContext } from "./types";
import { hostOs, resolveWindowsExecutable } from "./platform";

/** POSIX `sh` script that sets `p` to where `$1` is on PATH, or exits nonzero.
 *  WSL appends the Windows PATH, so a bare name can resolve to a Windows npm shim under /mnt/<drive>
 *  that cannot run in Linux: those count as missing. An explicitly configured path is kept, and so
 *  is /mnt on other machines. Contains no single quotes, so callers may embed it in them. */
export const FIND_EXECUTABLE_SH = 'p=$(command -v -- "$1") || exit; case "$1:$p" in */*:*) ;; *:/mnt/[a-z]/*) if grep -qi microsoft /proc/sys/kernel/osrelease 2>/dev/null; then exit 1; fi;; esac';

/** Resolve daemon-local tools without sending interactive shell startup output to ACP stdio.
 *  On Windows `launch` starts npm shims as `node.exe <script>`; elsewhere it is the path itself. */
export async function agentExecutable(ctx: ModuleContext, grant: string, root: string, executable: string): Promise<{ path: string; pathEnv: string; launch: { executable: string; args: string[] } }> {
  if (hostOs(ctx) === "windows") {
    const found = await resolveWindowsExecutable(ctx, grant, root, executable);
    if (!found) throw new Error(`ACP adapter '${executable}' was not found on PATH. Install it for this user or configure an absolute executable path.`);
    return found;
  }
  for (const mode of ["-lc", "-ic"]) {
    // The user's shell initializes version managers, then a POSIX child performs the probe.
    // The executable stays in argv, including paths with spaces or shell metacharacters.
    const probe = `exec /bin/sh -c '${FIND_EXECUTABLE_SH}; printf "\\n__HATO_EXEC__=%s\\n__HATO_PATH__=%s\\n" "$p" "$PATH"' hato-agent-detect `;
    const quote = (s: string) => "'" + s.replace(/'/g, "'\\''") + "'";
    const result = await ctx.host.process.run(grant, {
      target: { kind: "local" }, executable: "/bin/sh",
      args: ["-c", 'exec "${SHELL:-/bin/sh}" "$1" "$2"', "hato-agent-shell", mode, probe + quote(executable)],
      cwd: root,
    }, { timeoutMs: 20000 });
    const path = /^__HATO_EXEC__=(.+)$/m.exec(result.stdout)?.[1];
    const pathEnv = /^__HATO_PATH__=(.+)$/m.exec(result.stdout)?.[1];
    if (result.code === 0 && path && pathEnv) return { path, pathEnv, launch: { executable: path, args: [] } };
  }
  throw new Error(`ACP adapter '${executable}' was not found in the daemon user's login or interactive shell PATH. Install it for that user on this machine or configure an absolute executable path.`);
}
