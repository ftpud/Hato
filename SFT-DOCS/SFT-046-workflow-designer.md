# SFT-046 — Designer blocks, fields and connections

| | |
| --- | --- |
| Covers | INC-005, INC-017 · `workflows-panel/designer.ts` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** a user can build a valid workflow graph entirely in the UI.

## Preconditions
- A saved workflow (SFT-045).

## Test sequence
1. **Do:** Open "Add block ⌄" and review the groups.
   **Expect:** Start & events, Agents, Steps, Ask the user, Agent tools and Other groups contain the documented block types.
2. **Do:** Add a `start_button`, a `script`, a `user_prompt` and a `text_input` block.
   **Expect:** Each block appears with editable fields and placeholders (`auto`, `/`, `200`, `Press Enter to rename`).
3. **Do:** Connect two blocks with Follow, then with Queue, Use and Path.
   **Expect:** Connection types are selectable and drawn distinctly; a Path connection labels its branch.
4. **Do:** Create a Loop connection back to an earlier block.
   **Expect:** The UI marks it as an intentional loop and validation permits it.
5. **Do:** Use "Add a reviewer agent that checks the script output".
   **Expect:** A configurator agent opens and, when accepted, adds a reviewer block.
6. **Do:** Configure Autopilot and custom instructions on an agent block.
   **Expect:** Toggles persist in the block settings and are reflected in the run's permission behavior.
7. **Do:** Delete a block with connected edges.
   **Expect:** A confirmation appears and orphaned connections are removed cleanly.
8. **Do:** Drag blocks and ports, then save and reopen.
   **Expect:** Positions and connections persist; validation reports any missing required field.

## Variants
- Plugin blocks appear under Other when installed (SFT-049).

## Known limits
- Connection "sparks" are payload boundaries, not block activity indicators.
