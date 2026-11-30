// SFT-020 — Git status, changesets and commit (headless tier). Uses fixture:remote (a bare
// origin for the project) so "Commit & push" can be checked against a real remote.

export default sft(async (ctx, env) => {
  const { root } = await openRootWorkspace(ctx);
  const git = async (args) => (await sh(root, `git ${args}`)).stdout.trim();
  const panel = () => render("git-panel");
  const badge = (t, scope, path) => find(byKey(t, `${scope}:${path}`), (n) => n.key === "badge")?.text ?? null;
  const fileRows = (t) => findAll(byKey(t, "files"), (n) => /^(tracked|untracked):/.test(n.key || "") && n.type === "row" && !!byKey(n, `file:${n.key}`)).map((n) => n.key.replace(/^(tracked|untracked):/, ""));
  const selectFiles = async (...paths) => { for (const p of paths) await ev("git-panel", `check:${p}`); };
  const refresh = async (pred, ms = 8000) => { await ev("git-panel", "refresh"); return waitRender("git-panel", pred, ms); };

  // M, A, D, R and U changes. "!" (conflict), "C" and "T" need a merge conflict, copy detection and a
  // type change; those badges are covered by the git service unit tests, not repeated here.
  await sh(root, "echo x >> README.md; git rm -q logo.bin; git mv src/main.rs src/app.rs; echo a > added.txt; git add added.txt; echo n > new.txt; echo o > other.txt");

  await step("s1", async () => {
    const t = await refresh((t) => !!byKey(t, "untracked:new.txt") && !!byKey(t, "tracked:src/app.rs"));
    check("Changes and Untracked groups are shown", t && /^Changes · \d+$/.test(byKey(t, "group:false")?.label || "") && /^Untracked · \d+$/.test(byKey(t, "group:true")?.label || ""), t && outline(byKey(t, "files")));
    const want = { "README.md": ["tracked", /^M\b/], "added.txt": ["tracked", /^A\b/], "logo.bin": ["tracked", /^D\b/], "src/app.rs": ["tracked", /^R\b/], "new.txt": ["untracked", /^U\b/] };
    for (const [p, [scope, re]] of Object.entries(want)) check(`${p} shows ${re.source.slice(1, 2)} badge`, t && re.test(badge(t, scope, p) || ""), t && badge(t, scope, p));
    check("rename shows old → new", t && /src\/main\.rs → src\/app\.rs/.test(byKey(t, "file:tracked:src/app.rs")?.tooltip || ""));
    check('filter "Filter changed files…" exists', t && byKey(t, "filter")?.placeholder === "Filter changed files…");
    await ev("git-panel", "filter", { value: "new" });
    const filtered = fileRows(await panel());
    check("filter narrows the list", JSON.stringify(filtered) === JSON.stringify(["new.txt"]), filtered);
    await ev("git-panel", "filter", { value: "" });
  }, { modules: ["git-panel"] });

  await step("s2", async () => {
    await ev("git-panel", "diff", { value: "README.md" });
    let v = await waitRender("viewer", (t) => byKey(t, "path")?.text === "Changes in README.md" && !!find(t, (n) => n.type === "diff"), 10000);
    check("single click shows the diff", !!v, outline(await render("viewer")));
    await ev("git-panel", "edit", { value: "added.txt" });
    v = await waitRender("viewer", (t) => byKey(t, "path")?.text === "added.txt" && !!find(t, (n) => n.type === "codeViewer" && n.editable === true), 10000);
    check("double click opens the file in the editor", !!v, outline(await render("viewer")));
  }, { modules: ["git-panel", "viewer"] });

  await step("s3", async () => {
    await selectFiles("other.txt");
    await ev("git-panel", "newSet");
    check("New changeset asks for a name", !!byKey(await panel(), "set-name"));
    await ev("git-panel", "createSet", { inputs: { "set-name": "Later" } });
    let t = await panel();
    const setBtn = find(byKey(t, "sets"), (n) => /^Later \(\d+\)$/.test(n.text || ""));
    check("changeset is created with the selected file", setBtn && setBtn.text === "Later (1)", outline(byKey(t, "sets")));
    check("the changeset lists the moved file", JSON.stringify(fileRows(t)) === JSON.stringify(["other.txt"]), fileRows(t));
    await ev("git-panel", "set", { value: "main" });
    t = await panel();
    check('"Changes" still shows the rest', !fileRows(t).includes("other.txt") && fileRows(t).includes("README.md"), fileRows(t));
    await selectFiles("new.txt");
    const move = byKey(await panel(), "move");
    const option = (move?.options || []).find((o) => /Later/.test(o.label || o.text || ""));
    check('"Move selected to…" offers the changeset', !!option, move);
    if (option) {
      await ev("git-panel", "move", { value: option.value });
      t = await panel();
      check("Move selected to… moves the file", fileRows(t).includes("new.txt") && fileRows(t).includes("other.txt"), fileRows(t));
      await ev("git-panel", "set", { value: "main" });
    }
  }, { modules: ["git-panel"] });

  await step("s4", async () => {
    const before = await git("rev-parse HEAD");
    await selectFiles("README.md", "added.txt");
    await ev("git-panel", "message", { value: "SFT selected commit" });
    check("Commit selected is enabled", byKey(await panel(), "commit")?.disabled === false);
    await ev("git-panel", "commit");
    const head = await until(async () => { const h = await git("rev-parse HEAD"); return h !== before ? h : null; }, 15000);
    check("a commit is created", !!head);
    check("commit has the typed message", (await git("log -1 --format=%s")) === "SFT selected commit", await git("log -1 --format=%s"));
    const files = (await git("show --name-only --format= HEAD")).split("\n").filter(Boolean).sort();
    check("only the selected files are committed", JSON.stringify(files) === JSON.stringify(["README.md", "added.txt"]), files);
    const status = await git("status --porcelain");
    check("committed files are clean; others remain", !/README\.md|added\.txt/.test(status) && /logo\.bin/.test(status), status);
    const t = await waitRender("git-panel", (t) => !byKey(t, "tracked:README.md"), 8000);
    check("panel no longer lists committed files", !!t);
  }, { modules: ["git-panel"] });

  await step("s5", async () => {
    await sh(root, "echo pushed > pushed.txt; echo more >> README.md");
    await refresh((t) => !!byKey(t, "untracked:pushed.txt"));
    await selectFiles("pushed.txt");
    await ev("git-panel", "message", { value: "SFT commit and push" });
    await ev("git-panel", "commitPush");
    const remoteHead = await until(async () => { const r = await sh(root, `git --git-dir="${env.HATO_T_REMOTE}" log -1 --format=%s main`); return r.stdout.trim() === "SFT commit and push" ? r : null; }, 20000);
    check("the remote receives the commit", !!remoteHead, (await sh(root, `git --git-dir="${env.HATO_T_REMOTE}" log -3 --oneline main`)).stdout);
    const files = (await git("show --name-only --format= HEAD")).split("\n").filter(Boolean);
    check("only the selected file is in the pushed commit", JSON.stringify(files) === JSON.stringify(["pushed.txt"]), files);
    check("pushed content is complete", (await git("show HEAD:pushed.txt")) === "pushed");
  }, { modules: ["git-panel"] });

  await step("s6", async () => {
    const before = await git("rev-parse HEAD");
    await ev("git-panel", "message", { value: "nothing selected" });
    check("Commit is disabled with no selection", byKey(await panel(), "commit")?.disabled === true && byKey(await panel(), "commitPush")?.disabled === true);
    await selectFiles("README.md");
    await ev("git-panel", "message", { value: "" });
    const t = await panel();
    const blocked = byKey(t, "commit")?.disabled === true;
    if (!blocked) await ev("git-panel", "commit");
    await sleep(1500);
    const after = await panel();
    const explained = blocked || /message/i.test(allText(after));
    evidence("empty message state", { disabled: byKey(t, "commit")?.disabled, text: allText(after).split("\n").filter((l) => /message|error|empty/i.test(l)) });
    check("empty message is blocked or explained", explained, allText(after));
    check("no commit is created", (await git("rev-parse HEAD")) === before, await git("log -2 --oneline"));
    await selectFiles("README.md");
  }, { modules: ["git-panel"] });

  await step("s7", async () => {
    await setSetting("git-panel", "git-panel", "autoRefresh", false);
    await sh(root, "echo late > late.txt");
    await sleep(4000);
    check("with automatic refresh off, external changes wait for Refresh", !byKey(await panel(), "untracked:late.txt"));
    await ev("git-panel", "refresh");
    check('"Refresh Git status" shows the change', !!(await waitRender("git-panel", (t) => !!byKey(t, "untracked:late.txt"), 8000)));
    await setSetting("git-panel", "git-panel", "autoRefresh", true);
    await sh(root, "echo later > later.txt");
    check("with automatic refresh on, external changes appear by themselves", !!(await waitRender("git-panel", (t) => !!byKey(t, "untracked:later.txt"), 15000)));
  }, { modules: ["git-panel"] });
});
