# SFT-053 — SSH host keys, password login and connection limits

| | |
| --- | --- |
| Covers | INC-007 · kernel SSH adapter |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** SSH connections are authenticated safely and limits are reported, not hidden.

## Preconditions
- SSH host with known and unknown keys; key, agent and password auth available.

## Test sequence
1. **Do:** Connect to a host with a key in `known_hosts`.
   **Expect:** Connection succeeds without a prompt.
2. **Do:** Connect to a host with a new key.
   **Expect:** A native prompt shows the SHA256 fingerprint; accepting stores it, rejecting cancels.
3. **Do:** Replace the host key and reconnect.
   **Expect:** Hato always rejects the changed key and shows a clear warning; no automatic acceptance.
4. **Do:** Connect using a key from the SSH agent, then using a passphrase-protected key via agent.
   **Expect:** Both work; a passphrase key without an agent reports that agent-only support is required.
5. **Do:** Attempt password login from a non-gesture context.
   **Expect:** `ENEEDAUTH` is returned; adding/selecting a project makes the native password prompt available.
6. **Do:** Open 16 connections to one machine and try one more.
   **Expect:** The 17th uses a fallback connection or reports the limit rather than hanging.
7. **Do:** Define a host alias in `~/.ssh/config` and try to use it.
   **Expect:** Hato does not read the config; the user must enter host, user, port and path explicitly.
8. **Do:** Try ProxyJump/ProxyCommand and host certificates.
   **Expect:** These are unsupported and reported clearly rather than failing cryptically.

## Variants
- Windows: verify agent integration with Windows OpenSSH agent or Pageant and keys under `%USERPROFILE%\.ssh`.

## Known limits
- Only the key *path* is stored; key material is never copied into Hato settings.
