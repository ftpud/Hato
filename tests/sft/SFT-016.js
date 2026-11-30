// SFT-016 — Editor tabs, autosave, Markdown and diffs (headless tier).
// Native typing is simulated with the codeViewer's changeAction ("edit" + full text), which is
// exactly what the native editor sends after its debounce.

export default sft(async (ctx, env) => {
  const { workspaceId, root } = await openRootWorkspace(ctx);
  const call = (m, f, a, o) => ctx.modules.call(m, f, a || {}, o);
  const disk = (rel) => readFile(`${root}/${rel}`);
  const statusText = async () => byKey(await render("viewer"), "save-state")?.text ?? null;
  const tabs = async () => (byKey(await render("viewer"), "tabs")?.children || []).map((n) => n.key);

  /** Open a workspace file in the editor and wait until it is the current, loaded document. */
  async function open(rel) {
    await call("workspace", "view.patch", { workspaceId, patch: { previewPath: rel } });
    const t = await waitRender("viewer", (t) => byKey(t, "path")?.text === rel && (find(t, (n) => n.type === "codeViewer" && n.document) || find(t, (n) => n.type === "markdown")), 15000);
    if (!t) throw new Error(`${rel} did not open`);
    return find(t, (n) => n.type === "codeViewer")?.document ?? find(t, (n) => n.type === "markdown" && n.document)?.document ?? null;
  }
  const edit = (document, text) => ev("viewer", "edit", { value: { document, text } });

  const KEYS = { "Autosave": "autosave", "Autosave delay": "autosaveDelay", "Edit files": "editable" };
  const setting = (label, value) => setSetting("viewer", "viewer", KEYS[label], value);

  await sh(root, "printf 'one\\n' > a.txt; printf 'two\\n' > b.txt; printf 'three\\n' > c.txt; printf 'four\\n' > d.txt; git add -A; git -c user.email=t@t -c user.name=t commit -qm 'sft fixtures'");

  await step("s1", async () => {
    await T("test.approvalLog", { clear: true });
    const doc = await open("src/main.rs");
    await edit(doc, "fn main() {}\n// s1\n");
    const saved = await until(async () => (await disk("src/main.rs")).includes("// s1"), 10000);
    check("edit is written to disk", saved, await disk("src/main.rs"));
    const approvals = await T("test.approvalLog");
    evidence("approvals", approvals);
    check("first save asks for write access", approvals.some((a) => a.operation === "capabilities.fsWrite" && a.module === "files"), approvals);
    check("status reads Saved", await until(async () => (await statusText()) === "Saved"), await statusText());
  }, { modules: ["viewer"] });

  await step("s2", async () => {
    await setting("Autosave", false);
    const doc = await open("a.txt");
    await edit(doc, "one\nmanual\n");
    check("autosave off: status shows Unsaved", await until(async () => (await statusText()) === "Unsaved", 3000), await statusText());
    check("autosave off: a Save button is offered", !!byKey(await render("viewer"), "save"));
    await sleep(2500);
    check("autosave off: nothing is written without saving", !(await disk("a.txt")).includes("manual"), await disk("a.txt"));
    await ev("viewer", "save");
    check("Save writes the file", await until(async () => (await disk("a.txt")).includes("manual"), 5000), await disk("a.txt"));

    await setting("Autosave delay", "2000");
    await setting("Autosave", true);
    const doc2 = await open("a.txt");
    await edit(doc2, "one\nauto\n");
    await sleep(1000);
    check("autosave waits for the delay", !(await disk("a.txt")).includes("auto"), await disk("a.txt"));
    check("autosave writes after the delay", await until(async () => (await disk("a.txt")).includes("auto"), 6000), await disk("a.txt"));
    await setting("Autosave delay", "300");
  }, { modules: ["viewer", "settings"] });

  await step("s3", async () => {
    await ev("viewer", "closeAll", { value: (await tabs())[0] });
    for (const f of ["a.txt", "b.txt", "c.txt", "d.txt"]) await open(f);
    check("four tabs open", JSON.stringify(await tabs()) === JSON.stringify(["a.txt", "b.txt", "c.txt", "d.txt"]), await tabs());
    const tab = find(byKey(await render("viewer"), "tabs"), (n) => n.middleClickAction === "close:a.txt");
    check("tabs close on middle-click", !!tab);
    await ev("viewer", tab.middleClickAction);
    check("middle-click closes exactly that tab", JSON.stringify(await tabs()) === JSON.stringify(["b.txt", "c.txt", "d.txt"]), await tabs());
    await ev("viewer", "close:d.txt");
    check("Close closes exactly that tab", JSON.stringify(await tabs()) === JSON.stringify(["b.txt", "c.txt"]), await tabs());
    await open("a.txt"); await open("d.txt");
    await ev("viewer", "closeOthers", { value: "c.txt" });
    check("Close others keeps only the chosen tab", JSON.stringify(await tabs()) === JSON.stringify(["c.txt"]), await tabs());
    await open("a.txt"); await open("b.txt");
    await ev("viewer", "closeRight", { value: "a.txt" });
    check("Close all to the right keeps tabs up to the chosen one", JSON.stringify(await tabs()) === JSON.stringify(["c.txt", "a.txt"]), await tabs());
    await ev("viewer", "closeAll", { value: "a.txt" });
    check("Close all closes every tab", (await tabs()).length === 0, await tabs());

    await setting("Autosave", false);
    const doc = await open("b.txt");
    await edit(doc, "two\nunsaved\n");
    await until(async () => (await statusText()) === "Unsaved", 3000);
    await ev("viewer", "close:b.txt");
    const content = await disk("b.txt");
    const still = await tabs();
    check("closing a tab with unsaved edits does not discard them", content.includes("unsaved") || still.includes("b.txt"), { content, tabs: still });
    await setting("Autosave", true);
  }, { modules: ["viewer"] });

  await step("s4", async () => {
    await sh(root, "printf '# alpha\\n\\nSome *text*.\\n' > NOTES.md");
    await open("NOTES.md");
    let t = await render("viewer");
    const toggle = byKey(t, "markdown-mode");
    check("Markdown files offer a Preview/Source toggle", !!toggle, outline(t));
    if (find(t, (n) => n.type === "markdown")) await ev("viewer", "toggleMarkdown"); // start in Source
    t = await waitRender("viewer", (t) => byKey(t, "markdown-mode")?.text === "Preview");
    check("Source mode shows the editor", t && !!find(t, (n) => n.type === "codeViewer" && n.document));
    const doc = find(t, (n) => n.type === "codeViewer").document;
    await edit(doc, "# alpha\n\nEdited in source.\n");
    await until(async () => (await disk("NOTES.md")).includes("Edited in source"), 5000);
    await ev("viewer", "toggleMarkdown");
    t = await waitRender("viewer", (t) => !!find(t, (n) => n.type === "markdown"));
    check("Preview renders Markdown", !!t, t && outline(t));
    const md = t && find(t, (n) => n.type === "markdown");
    // Headless edits arrive as changeAction events and do not mutate the native buffer, so prove the
    // wiring instead: Preview renders either the edited text or the very document Source edits.
    const shown = md && (md.text ?? (md.document ? (await T("test.document", { handle: md.document })).head : ""));
    evidence("preview", { document: md?.document, sourceDocument: doc, shown });
    check("Preview shows the Source edits (same document or edited text)", !!md && (md.document === doc || (typeof shown === "string" && shown.includes("Edited in source"))), { previewDocument: md?.document, sourceDocument: doc, shown });
  }, { modules: ["viewer"] });

  await step("s5", async () => {
    await setting("Autosave", false);
    let doc = await open("c.txt");
    await edit(doc, "three\nmine\n");
    await sleep(300);
    await sh(root, "printf 'three\\ntheirs\\n' > c.txt");
    await sleep(1200);
    await ev("viewer", "save");
    let t = await waitRender("viewer", (t) => !!byKey(t, "reload") && !!byKey(t, "overwrite"), 8000);
    check("external change offers Overwrite and Reload", !!t, outline(await render("viewer")));
    await ev("viewer", "reload");
    await until(async () => (await statusText()) === "Saved", 5000);
    check("Reload keeps the file from disk", (await disk("c.txt")).includes("theirs"), await disk("c.txt"));

    doc = await open("c.txt");
    await edit(doc, "three\nmine again\n");
    await sleep(300);
    await sh(root, "printf 'three\\ntheirs again\\n' > c.txt");
    await sleep(1200);
    await ev("viewer", "save");
    t = await waitRender("viewer", (t) => !!byKey(t, "overwrite"), 8000);
    check("second conflict offers Overwrite", !!t);
    await ev("viewer", "overwrite");
    check("Overwrite writes the editor's text", await until(async () => (await disk("c.txt")).includes("mine again"), 5000), await disk("c.txt"));
    await setting("Autosave", true);
  }, { modules: ["viewer"] });

  await step("s6", async () => {
    await sh(root, "printf 'l1\\nl2\\nl3\\nl4\\nl5\\nl6\\nl7\\nl8\\nl9\\nl10\\n' > hunks.txt; git add hunks.txt; git -c user.email=t@t -c user.name=t commit -qm hunks; printf 'l1\\nCHANGED2\\nl3\\nl4\\nl5\\nl6\\nl7\\nl8\\nCHANGED9\\nl10\\n' > hunks.txt");
    await open("hunks.txt");
    let t = await waitRender("viewer", (t) => (find(t, (n) => n.type === "codeViewer")?.lineMarkers || []).length >= 2, 8000);
    check("the changed file shows two hunk markers", !!t, t ? null : outline(await render("viewer")));
    await ev("viewer", "showHunk", { value: { marker: 0 } });
    t = await waitRender("viewer", (t) => !!byKey(t, "hunk"));
    check("a hunk opens with Previous/Next/Roll back/Close", t && byKey(t, "prev") && byKey(t, "next") && byKey(t, "rollback"), t && outline(byKey(t, "hunk")));
    check("Previous is disabled on the first hunk", t && byKey(t, "prev")?.disabled === true);
    const first = byKey(t, "hunk")?.title;
    await ev("viewer", "stepHunk", { value: 1 });
    t = await render("viewer");
    check("Next moves to the second hunk", byKey(t, "hunk")?.title !== first && byKey(t, "next")?.disabled === true, byKey(t, "hunk")?.title);
    await ev("viewer", "stepHunk", { value: -1 });
    check("Previous moves back", byKey(await render("viewer"), "hunk")?.title === first);
    await ev("viewer", "rollbackHunk");
    check("Roll back restores the hunk from HEAD", await until(async () => { const d = await disk("hunks.txt"); return d.includes("\nl2\n") && d.includes("CHANGED9"); }, 5000), await disk("hunks.txt"));
    await ev("viewer", "showHunk", { value: { marker: 0 } });
    await ev("viewer", "closeHunk");
    check("Close dismisses the hunk", !byKey(await render("viewer"), "hunk"));
  }, { modules: ["viewer"] });

  await step("s7", async () => {
    const doc = await open("src/main.rs");
    await ev("viewer", "viewHistory", { value: { document: doc, value: "file" } });
    let t = await waitRender("viewer", (t) => !!find(t, (n) => n.type === "window" && /^file-history/.test(n.key)), 8000);
    const w = t && find(t, (n) => n.type === "window" && /^file-history/.test(n.key));
    check("View file history opens a history window for the file", w && w.title === "History of main.rs", w && w.title);
    check("history lists the file's commits", w && !!find(w, (n) => n.type === "tree" && n.rows?.length), w && outline(w));
    await ev("viewer", "history.closed");
    await ev("viewer", "viewHistory", { value: { document: doc, value: "selection", selection: { start: { line: 0, character: 0 }, end: { line: 1, character: 0 } } } });
    t = await waitRender("viewer", (t) => !!find(t, (n) => n.type === "window" && /^file-history/.test(n.key) && /, /.test(n.title || "")), 8000);
    const sel = t && find(t, (n) => n.type === "window" && /^file-history/.test(n.key));
    evidence("selection history title", sel?.title);
    check("View selection history names the line range", sel && /History of main\.rs, .*1/.test(sel.title), sel && sel.title);
    await ev("viewer", "history.closed");
  }, { modules: ["viewer"] });

  await step("s8", async () => {
    await setting("Edit files", false);
    await open("a.txt");
    const t = await render("viewer");
    const cv = find(t, (n) => n.type === "codeViewer");
    check("editor is read-only", cv && cv.editable === false && !cv.changeAction, cv && { editable: cv.editable, changeAction: cv.changeAction });
    const text = allText(t);
    evidence("visible text", text);
    check("the editor explains how to enable editing", /edit files|read-only|enable editing/i.test(text), text);
    await setting("Edit files", true);
  }, { modules: ["viewer"] });
});
