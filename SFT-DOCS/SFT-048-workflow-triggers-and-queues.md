# SFT-048 — HTTP, socket and file triggers with queues

| | |
| --- | --- |
| Covers | INC-017 · `workflow-runner/triggers.ts`, `workflows-panel` |
| Platforms | All (no named pipes/FIFO on Windows) |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** workflows can be started externally and queue work between blocks.

## Preconditions
- A workflow with an HTTP trigger, a socket trigger, a file trigger and a Queue connection.

## Test sequence
1. **Do:** Arm an HTTP trigger and POST a JSON payload to its URL.
   **Expect:** A run starts with the payload available to blocks; a GET or malformed payload is rejected clearly.
2. **Do:** Send many concurrent requests to fill the queue.
   **Expect:** The queue is FIFO; when full, requests receive 503 rather than being dropped silently.
3. **Do:** Arm a socket trigger on a free port and send a message.
   **Expect:** The trigger fires; disarming releases the port so it can be reused.
4. **Do:** Try to arm a trigger on a port already in use.
   **Expect:** A clear port-in-use error is shown and the workflow stays disarmed.
5. **Do:** Arm a file trigger on a watched file and modify it.
   **Expect:** The run starts when the file changes; watcher exclusions from Settings apply.
6. **Do:** Connect two blocks with a Queue edge and send several items.
   **Expect:** Items are processed one at a time in order; a Follow edge would instead run concurrently.
7. **Do:** Use a Text Input block with a queued run.
   **Expect:** Input is passed to the queued item and does not block unrelated runs.
8. **Do:** Restart the daemon and re-arm triggers.
   **Expect:** Triggers can be armed again; runs themselves do not survive the daemon restart (documented).

## Variants
- Windows: named pipes and FIFO triggers are unavailable; use socket/HTTP instead.

## Known limits
- Trigger normalization rejects invalid configurations with a validation message.
