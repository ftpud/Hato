//! GPUI shell: one native window that renders the keyed UI trees produced by TS UI modules,
//! hosts native controls (inputs, code viewer, terminal) whose state is keyed by stable keys,
//! and owns the trusted chrome (approval dialogs, safe mode). Never blocks on JS: trees arrive
//! asynchronously through the UI bridge and are cached.
pub mod interact;
mod motion;
mod node_motion;
#[cfg(all(test, feature = "snapshot", unix))]
mod node_motion_tests;
mod node_paint;
mod panel_view;
mod scrollbar_layer;
pub(crate) mod redraw_stats;
mod window_chrome;
mod canvas;
mod controls;
mod editor;
mod editor_hover;
pub mod terminal_view;
mod surface_view;
mod theme;
mod images;
mod lazy_list;
mod style;
mod transcript_scroll;
mod scroll_chain;
mod tree;
mod tab_strip;
mod security;
#[cfg(feature = "snapshot")]
pub mod snapshot;

use crate::bridge::{UiBridge, UiMsg};
use crate::config::Config;
use crate::host::pty::PtySession;
use crate::kernel::Kernel;
use crate::ops::Document;
use futures::StreamExt;
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::checkbox::Checkbox;
use gpui_component::input::{EditorState, Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_component::menu::{ContextMenuExt, DropdownMenu, PopupMenuItem};
use gpui_component::diff::{Diff, DiffFile, DiffMode, DiffState};
use gpui_component::text::{TextView, TextViewStyle};
use gpui_component::scroll::{Scrollbar, ScrollbarMode};
use gpui_kit::base::{GlobalState, SelectableText};
use gpui_component::{h_flex, v_flex, ActiveTheme, Disableable, Sizable, TitleBar};
use gpui_kit::*;
use gpui_kit::prelude::FluentBuilder;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};
use terminal_view::TerminalView;

#[derive(Clone)]
enum AnyInput {
    Line(Entity<InputState>),
    Area(Entity<TextareaState>),
}

impl AnyInput {
    fn value(&self, cx: &App) -> String {
        match self {
            AnyInput::Line(e) => e.read(cx).value().to_string(),
            AnyInput::Area(e) => e.read(cx).value().to_string(),
        }
    }
}

struct InputSlot {
    input: AnyInput,
    applied: Option<String>,
    /// Values this input reported through `changeAction` that the module may echo back as `value`.
    /// Echoes are acknowledged without `set_value`, which would reset the caret mid-typing.
    echoes: Vec<String>,
    _sub: Subscription,
}

/// Per-editor assistance driven by text changes: parameter hints and auto-import of accepted
/// completions. Policy (what to request, how to present items) stays in the rendering module.
struct EditorAssist {
    module: String, args: Value, resolve: String, signature_method: String, triggers: Vec<String>,
    prev: String, offered: editor::Offered,
    /// Active signature help (LSP SignatureHelp) and the caret offset it was requested at.
    signature: Option<(Value, usize)>, signature_pending: bool, signature_cursor: usize, seq: u64,
    _subs: Vec<Subscription>,
}

pub struct Shell {
    kernel: Arc<Kernel>,
    trees: HashMap<String, Arc<Value>>,
    panel_plans: HashMap<String, panel_view::Plan>,
    /// Owned tree / lazy-list node data reused until the module publishes its next UI snapshot.
    tree_nodes: HashMap<(String, String), Arc<Value>>,
    /// Per tree: (row count, first row key) when `endReachedAction` last fired.
    tree_end_fired: HashMap<(String, String), (usize, String)>,
    tree_navigation: HashMap<(String, String), tree::TreeNavigation>,
    tab_strips: HashMap<(String, String), tab_strip::TabStrip>,
    render_errors: HashMap<String, String>,
    inputs: HashMap<(String, String), InputSlot>,
    sliders: HashMap<(String, String), controls::SliderSlot>,
    colors: HashMap<(String, String), controls::ColorSlot>,
    editors: HashMap<String, (Entity<EditorState>, Instant)>,
    /// Editable code viewers: change subscription and the latest (module, key, action, debounce)
    /// binding from the tree, keyed by document handle.
    editor_subs: HashMap<String, Subscription>,
    editor_views: HashMap<String, Entity<editor::EditorView>>,
    editor_hovers: HashMap<(String, String), editor_hover::HoverBinding>,
    rendered_editor_hovers: HashSet<(String, String)>,
    editor_search: HashMap<String, String>,
    editor_bind: HashMap<String, (String, String, String, u64)>,
    editor_seq: HashMap<String, u64>,
    editor_syntax: HashMap<String, Value>,
    /// Per-editor semantic name refinements (`codeViewer.nameCaptures`), shared with its highlighter.
    editor_names: HashMap<String, (Value, editor::NameCaptures)>,
    editor_reveal: HashMap<String, String>,
    editor_wrap: HashMap<String, bool>,
    editor_assist: HashMap<String, EditorAssist>,
    diffs: HashMap<String, (Entity<DiffState>, Instant)>,
    terminals: HashMap<String, Entity<TerminalView>>,
    surfaces: HashMap<(String, String, String), Entity<surface_view::SurfaceView>>,
    scrolls: HashMap<String, transcript_scroll::TranscriptScroll>,
    toasts: Vec<motion::Toast>,
    motion: motion::Motion,
    window_chrome: window_chrome::WindowChrome,
    modals: Vec<(String, String, Value)>,
    control_style: Value,
    scrollbar_layer: Option<scrollbar_layer::Registry>,
    in_title_bar: bool,
    approval_scroll: ScrollHandle,
    security_confirm: Option<FocusHandle>,
    /// The masked field of the current secret prompt, by request id. Never part of `inputs`, which
    /// modules receive with their events.
    approval_secret: Option<(String, Entity<InputState>, Subscription)>,
    show_safe_mode: bool,
    submit_queue: Vec<(String, String, String)>,
    lay: interact::Layout,
    /// Snapshot mode: render only this module's slot, filling the window.
    only_module: Option<String>,
}

fn sid(module: &str, path: &str) -> SharedString { format!("{module}::{path}").into() }

/// Node types that take mouse input, so they must not count as title bar drag area. Slots hold
/// arbitrary module content; labels, spacers and containers stay draggable.
fn blocks_title_bar_drag(ty: &str) -> bool {
    matches!(ty, "button" | "canvas" | "choice" | "dragHandle" | "dropdown" | "imagePicker" | "popover" | "select" | "slot" | "switch" | "tabs" | "textInput" | "toggle" | "tree")
}

fn find_ui_node<'a>(node: &'a Value, key: &str) -> Option<&'a Value> {
    if node["key"].as_str() == Some(key) { return Some(node); }
    node["children"].as_array()?.iter().find_map(|child| find_ui_node(child, key))
}

impl Shell {
    fn new(kernel: Arc<Kernel>, mut rx: futures::channel::mpsc::UnboundedReceiver<UiMsg>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.spawn_in(window, async move |this, cx| {
            while let Some(msg) = rx.next().await {
                let r = this.update_in(cx, |this, window, cx| this.on_msg(msg, window, cx));
                if r.is_err() {
                    break;
                }
            }
        })
        .detach();
        window.observe_window_visibility(|visibility, window, _| {
            if visibility.is_visible() { redraw_stats::cause("refresh:visible"); window.refresh(); }
        }).detach();
        #[cfg(target_os = "windows")]
        cx.observe_window_activation(window, |_, window, cx| {
            if window.is_window_active() { gpui_kit::base::apply_system_reduce_motion(cx); }
        }).detach();
        // Toast expiry / periodic refresh.
        cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(Duration::from_millis(1000)).await;
            if this.update(cx, |this, cx| {
                if !this.toasts.is_empty() { redraw_stats::cause("toasts"); cx.notify(); }
            }).is_err() {
                break;
            }
        })
        .detach();
        Shell {
            kernel,
            trees: HashMap::new(),
            panel_plans: HashMap::new(),
            tree_nodes: HashMap::new(),
            tree_end_fired: HashMap::new(),
            tree_navigation: HashMap::new(),
            tab_strips: HashMap::new(),
            render_errors: HashMap::new(),
            inputs: HashMap::new(),
            sliders: HashMap::new(),
            colors: HashMap::new(),
            editors: HashMap::new(),
            editor_subs: HashMap::new(),
            editor_views: HashMap::new(),
            editor_hovers: HashMap::new(),
            rendered_editor_hovers: HashSet::new(),
            editor_search: HashMap::new(),
            editor_bind: HashMap::new(),
            editor_seq: HashMap::new(),
            editor_syntax: HashMap::new(),
            editor_names: HashMap::new(),
            editor_reveal: HashMap::new(),
            editor_wrap: HashMap::new(),
            editor_assist: HashMap::new(),
            diffs: HashMap::new(),
            terminals: HashMap::new(),
            surfaces: HashMap::new(),
            scrolls: HashMap::new(),
            toasts: Vec::new(),
            motion: Default::default(),
            window_chrome: window_chrome::WindowChrome::new(window),
            modals: Vec::new(),
            control_style: Value::Null,
            scrollbar_layer: None,
            in_title_bar: false,
            approval_secret: None,
            approval_scroll: ScrollHandle::new(),
            security_confirm: None,
            show_safe_mode: false,
            submit_queue: Vec::new(),
            lay: Default::default(),
            only_module: None,
        }
    }

    fn on_msg(&mut self, msg: UiMsg, _window: &mut Window, cx: &mut Context<Self>) {
        match msg {
            UiMsg::Tree { module, tree, .. } => {
                redraw_stats::cause(format!("tree:{module}"));
                self.render_errors.remove(&module);
                self.tree_nodes.retain(|(owner, _), _| owner != &module);
                self.motion.tree_changed(&module);
                self.trees.insert(module, tree);
                cx.notify();
            }
            UiMsg::RenderError { module, error } => {
                redraw_stats::cause(format!("render-error:{module}"));
                self.render_errors.insert(module, error);
                cx.notify();
            }
            UiMsg::ModulesChanged | UiMsg::ApprovalsChanged => { redraw_stats::cause("modules-changed"); cx.notify() }
            UiMsg::TerminalDirty(h) => {
                redraw_stats::cause("terminal-output");
                if let Some(t) = self.terminals.get(&h) {
                    t.update(cx, |_, cx| cx.notify());
                }
            }
            UiMsg::SurfaceDirty(h) => {
                redraw_stats::cause("surface-frame");
                for ((handle, _, _), view) in &self.surfaces {
                    if handle == &h { view.update(cx, |v, cx| v.refresh(cx)); }
                }
            }
            UiMsg::TransferPath(save_name, tx) => {
                let directory = dirs::download_dir().filter(|path| path.is_dir()).or_else(dirs::home_dir);
                let rx = match save_name {
                    Some(name) => cx.prompt_for_new_path(directory.as_deref().unwrap_or(std::path::Path::new(".")), Some(&name)),
                    None => {
                        let rx = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Choose File".into()) });
                        cx.spawn(async move |_, _| {
                            let result = rx.await.map_err(|e| e.to_string()).and_then(|r| r.map_err(|e| e.to_string()))
                                .map(|paths| paths.and_then(|paths| paths.into_iter().next()));
                            let _ = tx.send(result);
                        }).detach();
                        return;
                    }
                };
                cx.spawn(async move |_, _| {
                    let result = rx.await.map_err(|e| e.to_string()).and_then(|r| r.map_err(|e| e.to_string()));
                    let _ = tx.send(result);
                }).detach();
            }
            UiMsg::PickFolder(tx) => {
                let rx = cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some("Choose Folder".into()) });
                cx.spawn(async move |_, _| {
                    let r = rx.await.ok().and_then(|r| r.ok()).flatten().and_then(|v| v.into_iter().next()).map(|p| p.to_string_lossy().into_owned());
                    let _ = tx.send(r);
                })
                .detach();
            }
            UiMsg::Toast { level, text } => {
                self.toasts.push(motion::Toast::new(level, text));
                cx.notify();
            }
            UiMsg::OpenUrl(url) => cx.open_url(&url),
            UiMsg::RevealPath(path) => cx.reveal_path(&path),
            UiMsg::Quit => cx.quit(),
        }
    }

    /// Fire a UI event to a module, attaching the current text of all its inputs.
    fn fire(kernel: &Arc<Kernel>, module: &str, inputs: &[(String, AnyInput)], action: &str, key: &str, row_key: Option<String>, value: Value, cx: &App) {
        let mut iv = serde_json::Map::new();
        for (k, i) in inputs {
            iv.insert(k.clone(), json!(i.value(cx)));
        }
        let ev = json!({"action": action, "key": key, "rowKey": row_key, "value": value, "inputs": iv});
        kernel.ui_event(module, ev);
    }

    /// Web links open natively; any other link (relative path, `file://`, absolute path) is
    /// routed to the owning module as `linkAction` with the raw href as `value`, so the module
    /// decides how to resolve and open it.
    fn markdown_links(&self, view: TextView, module: &str, key: &str, action: &str) -> TextView {
        if action.is_empty() {
            return view;
        }
        let (kernel, module, key, action) = (self.kernel.clone(), module.to_string(), key.to_string(), action.to_string());
        view.on_link_click(move |href, _, _, cx| {
            let lower = href.to_ascii_lowercase();
            if ["http://", "https://", "mailto:"].iter().any(|p| lower.starts_with(p)) {
                cx.open_url(href);
            } else {
                Self::fire(&kernel, &module, &[], &action, &key, None, json!(href.to_string()), cx);
            }
        })
    }

    /// React to an editor text change: auto-import for an accepted completion, and parameter hints.
    fn editor_changed(&mut self, h: &str, st: &Entity<EditorState>, window: &mut Window, cx: &mut Context<Self>) {
        let kernel = self.kernel.clone();
        let Some(assist) = self.editor_assist.get_mut(h) else { return };
        let text = st.read(cx).value().to_string();
        let prev = std::mem::replace(&mut assist.prev, text.clone());
        let change = editor::inserted(&prev, &text);
        let call_args = |assist: &EditorAssist, text: &str, offset: usize| {
            let mut args = assist.args.as_object().cloned().unwrap_or_default();
            args.insert("document".into(), json!(h)); args.insert("text".into(), json!(text));
            args.insert("position".into(), editor::position_json(text, offset));
            args
        };
        // Auto-import: an insertion of 2+ characters that completes an offered item's text.
        if !assist.resolve.is_empty() {
            let fresh = assist.offered.borrow().as_ref().is_some_and(|(at, _)| at.elapsed() < Duration::from_secs(120));
            if let (true, Some((start, segment))) = (fresh, change.as_ref()) {
                let end = start + segment.len();
                let items = assist.offered.borrow().as_ref().map(|(_, items)| items.clone()).unwrap_or_default();
                let matches: Vec<&lsp_types::CompletionItem> = if segment.chars().count() < 2 { vec![] } else {
                    items.iter().filter(|i| { let t = editor::completion_text(i); !t.is_empty() && t.ends_with(segment.as_str()) && text[..end].ends_with(t) }).collect()
                };
                // The menu does not report which row was chosen: only act when every match is the
                // same symbol (or overloads of one callable), never guess between classes.
                let callable = |i: &&lsp_types::CompletionItem| matches!(i.kind, Some(lsp_types::CompletionItemKind::METHOD | lsp_types::CompletionItemKind::FUNCTION | lsp_types::CompletionItemKind::CONSTRUCTOR));
                let unambiguous = !matches.is_empty() && (matches.iter().all(|i| i.label == matches[0].label) || matches.iter().all(callable));
                if unambiguous {
                    let item = matches[0].clone();
                    *assist.offered.borrow_mut() = None;
                    let mut args = call_args(assist, &text, end);
                    args.insert("item".into(), json!(item));
                    let task = editor::module_call(&kernel, &assist.module, &assist.resolve, Value::Object(args), cx);
                    let st = st.clone();
                    cx.spawn_in(window, async move |_, cx| {
                        let Ok(value) = task.await else { return };
                        let Ok(item) = serde_json::from_value::<lsp_types::CompletionItem>(value) else { return };
                        let edits = item.additional_text_edits.unwrap_or_default();
                        if edits.is_empty() { return; }
                        let _ = st.update_in(cx, |state, window, cx| editor::apply_text_edits(state, &edits, window, cx));
                    }).detach();
                }
            }
        }
        self.refresh_signature(h, st, cx);
    }

    fn refresh_signature(&mut self, h: &str, st: &Entity<EditorState>, cx: &mut Context<Self>) {
        let kernel = self.kernel.clone();
        let Some(assist) = self.editor_assist.get_mut(h) else { return };
        if assist.signature_method.is_empty() { return; }
        let state = st.read(cx);
        let text = state.value().to_string();
        let cursor = state.cursor();
        assist.signature_cursor = cursor;
        let trigger = editor::signature_trigger(&text, cursor, &assist.triggers);
        if trigger.is_none() && assist.signature.is_none() && !assist.signature_pending { return; }
        let mut args = assist.args.as_object().cloned().unwrap_or_default();
        args.insert("document".into(), json!(h)); args.insert("text".into(), json!(text));
        args.insert("position".into(), editor::position_json(&text, cursor));
        assist.seq += 1;
        let seq = assist.seq;
        assist.signature_pending = true;
        if let Some((help, _)) = &assist.signature { args.insert("context".into(), json!({"isRetrigger": true, "triggerKind": 3, "activeSignatureHelp": help})); }
        else { args.insert("context".into(), match trigger {
            Some(trigger) => json!({"isRetrigger": false, "triggerKind": 2, "triggerCharacter": trigger}),
            None => json!({"isRetrigger": true, "triggerKind": 3}),
        }); }
        let task = editor::module_call(&kernel, &assist.module, &assist.signature_method, Value::Object(args), cx);
        let h = h.to_string();
        cx.spawn(async move |this, cx| {
            let result = task.await.ok().filter(|v| v["signatures"].as_array().is_some_and(|s| !s.is_empty()));
            let _ = this.update(cx, |this: &mut Shell, cx| {
                let Some(assist) = this.editor_assist.get_mut(&h) else { return };
                if assist.seq != seq { return; }
                assist.signature_pending = false;
                let anchor = assist.signature.as_ref().map(|(_, a)| *a).unwrap_or(cursor);
                let visible_change = assist.signature.is_some() || result.is_some();
                assist.signature = result.map(|help| (help, anchor.min(cursor)));
                if visible_change { cx.notify(); }
            });
        }).detach();
    }

    /// Parameter-hint popup above the caret: the active signature with its current parameter bold.
    fn signature_popup(&self, help: &Value, st: &Entity<EditorState>, cx: &App) -> Option<AnyElement> {
        let state = st.read(cx);
        let caret = state.range_to_bounds(&(state.cursor()..state.cursor()))?;
        let origin = state.input_bounds().origin;
        let signatures = help["signatures"].as_array()?;
        let index = help["activeSignature"].as_u64().unwrap_or(0) as usize;
        let signature = signatures.get(index.min(signatures.len().saturating_sub(1)))?;
        let label = signature["label"].as_str()?.to_string();
        let active = signature["activeParameter"].as_u64().or_else(|| help["activeParameter"].as_u64()).map(|i| i as usize);
        let range = active.and_then(|i| signature["parameters"].as_array()?.get(i).cloned()).and_then(|p| match &p["label"] {
            Value::String(name) => label.find(name.as_str()).map(|start| start..start + name.len()),
            Value::Array(o) if o.len() == 2 => {
                // UTF-16 offsets into the label.
                let to_byte = |units: u64| { let mut n = 0u64; label.char_indices().find(|(_, c)| { let hit = n >= units; n += c.len_utf16() as u64; hit }).map(|(b, _)| b).unwrap_or(label.len()) };
                Some(to_byte(o[0].as_u64()?)..to_byte(o[1].as_u64()?))
            }
            _ => None,
        });
        let mut highlights = vec![];
        if let Some(r) = range.filter(|r| r.start < r.end && label.is_char_boundary(r.start) && label.is_char_boundary(r.end)) {
            highlights.push((r, HighlightStyle { font_weight: Some(FontWeight::BOLD), color: Some(cx.theme().foreground), ..Default::default() }));
        }
        let line_h = state.line_height().unwrap_or(px(18.0));
        let x = (caret.origin.x - origin.x - px(12.0)).max(px(4.0));
        let y = caret.origin.y - origin.y;
        let top = if y > px(34.0) { y - px(30.0) } else { y + line_h + px(2.0) };
        Some(div().absolute().left(x).top(top).max_w(px(640.0)).px_2().py_1().rounded(px(5.0)).border_1().border_color(cx.theme().border)
            .bg(cx.theme().popover).shadow_md().text_sm().font_family(cx.theme().mono_font_family.clone()).text_color(cx.theme().muted_foreground)
            .child(h_flex().gap_2()
                .when(signatures.len() > 1, |d| d.child(div().text_xs().child(format!("{}/{}", index + 1, signatures.len()))))
                .child(StyledText::new(label).with_highlights(highlights)))
            .into_any_element())
    }

    fn note_echo(&mut self, ik: &(String, String), text: &str) {
        if let Some(slot) = self.inputs.get_mut(ik) {
            if slot.echoes.len() >= 64 { slot.echoes.remove(0); }
            slot.echoes.push(text.to_string());
        }
    }

    /// Allocate a module-owned input before sibling callbacks capture its handle. Cached panel
    /// bodies may otherwise keep a callback built before a later field was mounted.
    fn ensure_input_slot(&mut self, module: &str, key: &str, n: &Value, window: &mut Window, cx: &mut Context<Self>) {
        let ik = (module.to_string(), key.to_string());
        let multiline = n["multiline"].as_bool().unwrap_or(false);
        let value = n.get("value").and_then(|v| v.as_str()).map(str::to_owned);
        let s = |key: &str| n.get(key).and_then(|v| v.as_str()).unwrap_or("").to_owned();
        let b = |key: &str| n.get(key).and_then(|v| v.as_bool()).unwrap_or(false);
        if !self.inputs.contains_key(&ik) {
            let placeholder = s("placeholder");
            let submit = n.get("submitAction").and_then(|v| v.as_str()).map(|s| s.to_string());
            let k = self.kernel.clone();
            let m = module.to_string();
            let key2 = key.to_string();
            let change = n.get("changeAction").and_then(|v| v.as_str()).map(str::to_owned);
            let ik2 = ik.clone();
            let slot = if multiline {
                let st = cx.new(|cx| TextareaState::new(window, cx).placeholder(placeholder).submit_on_enter(submit.is_some()).default_value(value.clone().unwrap_or_default()));
                let sub = cx.subscribe_in(&st, window, move |this: &mut Shell, _st, ev: &InputEvent, _w, cx| {
                    if let (InputEvent::Change, Some(a)) = (ev, change.as_ref()) {
                        let text = _st.read(cx).value().to_string();
                        this.note_echo(&ik2, &text);
                        let inputs = this.module_inputs(&m);
                        Shell::fire(&k, &m, &inputs, a, &key2, None, json!(text), cx);
                    }
                    if let (InputEvent::PressEnter { shift: false, .. }, Some(a)) = (ev, submit.as_ref()) {
                        let inputs = this.module_inputs(&m);
                        Shell::fire(&k, &m, &inputs, a, &key2, None, Value::Null, cx);
                    }
                });
                InputSlot { input: AnyInput::Area(st), applied: value.clone(), echoes: Vec::new(), _sub: sub }
            } else {
                let secret = b("secret");
                let st = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).masked(secret).default_value(value.clone().unwrap_or_default()));
                if b("autoFocus") && !b("disabled") { window.focus(&st.read(cx).focus_handle(cx), cx); }
                let sub = cx.subscribe_in(&st, window, move |this: &mut Shell, _st, ev: &InputEvent, _w, cx| {
                    if let (InputEvent::Change, Some(a)) = (ev, change.as_ref()) {
                        let text = _st.read(cx).value().to_string();
                        this.note_echo(&ik2, &text);
                        let inputs = this.module_inputs(&m);
                        Shell::fire(&k, &m, &inputs, a, &key2, None, json!(text), cx);
                    }
                    if let (InputEvent::PressEnter { .. }, Some(a)) = (ev, submit.as_ref()) {
                        let inputs = this.module_inputs(&m);
                        Shell::fire(&k, &m, &inputs, a, &key2, None, Value::Null, cx);
                    }
                });
                InputSlot { input: AnyInput::Line(st), applied: value.clone(), echoes: Vec::new(), _sub: sub }
            };
            self.inputs.insert(ik.clone(), slot);
        }
    }

    fn module_inputs(&self, module: &str) -> Vec<(String, AnyInput)> {
        self.inputs.iter().filter(|((m, _), _)| m == module).map(|((_, k), s)| (k.clone(), s.input.clone())).collect()
    }

    // ---- node rendering ------------------------------------------------------------------------

    fn render_slot(&mut self, module: &str, mount: &str, depth: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if depth > 6 {
            return div().child("slot nesting too deep").into_any_element();
        }
        if !self.kernel.plugin_enabled(module) {
            // Disabled plugins leave their slot empty; the layout decides whether to show it at all.
            return div().into_any_element();
        }
        if let Some(err) = self.render_errors.get(module).cloned() {
            if self.trees.get(module).is_none() {
                return self.module_error(module, &err, cx);
            }
        }
        match self.trees.get(module).cloned() {
            Some(tree) => {
                let err = self.render_errors.get(module).cloned();
                if err.is_none() && !self.in_title_bar && self.panel_cacheable(module, &tree, window) {
                    return self.cached_panel(module, mount, tree, depth, window, cx);
                }
                let body = self.node(module, &tree, "", depth, window, cx);
                match err {
                    Some(e) => v_flex().size_full().min_h_0().overflow_hidden().child(self.error_strip(module, &e, cx)).child(div().flex_1().min_h_0().overflow_hidden().flex().flex_col().child(body)).into_any_element(),
                    None => body,
                }
            }
            None => {
                let status = self.kernel.router.last_error(module);
                match status {
                    Some(e) => self.module_error(module, &e, cx),
                    None => div().p_2().text_xs().text_color(cx.theme().muted_foreground).child(format!("{module}: loading…")).into_any_element(),
                }
            }
        }
    }

    fn error_strip(&self, module: &str, err: &str, cx: &mut Context<Self>) -> AnyElement {
        div().px_2().py_1().text_xs().bg(cx.theme().danger.opacity(0.15)).text_color(cx.theme().danger)
            .child(format!("{module} render failed (showing last good view): {}", err.lines().next().unwrap_or(""))).into_any_element()
    }

    fn module_error(&self, module: &str, err: &str, cx: &mut Context<Self>) -> AnyElement {
        let k = self.kernel.clone();
        let m = module.to_string();
        v_flex().gap_2().p_3().size_full().bg(cx.theme().danger.opacity(0.08))
            .child(div().text_sm().font_weight(FontWeight::BOLD).text_color(cx.theme().danger).child(format!("Module '{module}' is unavailable")))
            .child(div().text_xs().font_family(cx.theme().mono_font_family.clone()).child(err.chars().take(1500).collect::<String>()))
            .child(h_flex().gap_2()
                .child(Button::new(sid(module, "__retry")).label("Retry render").small().on_click({ let k = k.clone(); let m = m.clone(); move |_, _, _| k.request_render(&m) }))
                .child(Button::new(sid(module, "__rollback")).label("Roll back (native)").small().danger().on_click(move |_, _, _| {
                    let k = k.clone();
                    let m = m.clone();
                    std::thread::spawn(move || {
                        if let Err(e) = k.rollback(None, &m, None, false, false) {
                            k.ui.send(UiMsg::Toast { level: "error".into(), text: format!("rollback {m}: {e}") });
                        }
                    });
                })))
            .into_any_element()
    }

    fn apply_base(&self, mut d: Div, n: &Value, cx: &App) -> Div {
        let max_h = n.get("maxHeight").and_then(|h| h.as_f64());
        if n.get("grow").and_then(|g| g.as_bool()).unwrap_or(false) {
            d = d.flex_1().min_w_0().min_h_0();
        } else if let Some(h) = max_h {
            // Bounded but allowed to shrink when the panel is short.
            d = d.max_h(px(h as f32)).min_h_0().flex_shrink(1.0);
        } else {
            d = d.flex_shrink_0();
        }
        if let Some(w) = n.get("width").and_then(|w| w.as_f64()) {
            d = d.w(px(w as f32)).flex_none();
        }
        if let Some(h) = n.get("height").and_then(|w| w.as_f64()) {
            d = d.h(px(h as f32)).flex_none();
        }
        if let Some(w) = n.get("minWidth").and_then(|w| w.as_f64()) {
            d = d.min_w(px(w as f32));
        }
        if let Some(p) = n.get("padding").and_then(|w| w.as_f64()) {
            d = d.p(px(p as f32));
        }
        if let Some(g) = n.get("gap").and_then(|w| w.as_f64()) {
            d = d.gap(px(g as f32));
        }
        match n.get("bg").and_then(|b| b.as_str()) {
            Some("panel") => d = d.bg(cx.theme().title_bar),
            Some("muted") => d = d.bg(cx.theme().muted),
            Some("accent") => d = d.bg(cx.theme().accent),
            _ => {}
        }
        if n.get("border").and_then(|b| b.as_bool()).unwrap_or(false) {
            d = d.border_1().border_color(cx.theme().border).rounded(px(4.0));
        }
        d = match n["borderSide"].as_str() {
            Some("left") => d.border_l_1().border_color(cx.theme().border),
            Some("right") => d.border_r_1().border_color(cx.theme().border),
            _ => d,
        };
        if n["windowDrag"].as_bool().unwrap_or(false) {
            d = d.cursor_move().on_mouse_down(MouseButton::Left, |_, window, cx| {
                GlobalState::suppress_text_selection(cx);
                if !cfg!(target_os = "windows") {
                    window.start_window_move();
                    cx.stop_propagation();
                }
            });
            #[cfg(target_os = "windows")]
            { d = d.window_control_area(WindowControlArea::Drag); }
        }
        style::apply(d, &n["style"], cx)
    }

    fn children(&mut self, module: &str, n: &Value, path: &str, depth: usize, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let nodes = n["children"].as_array().map(Vec::as_slice).unwrap_or_default();
        let nodes = &nodes[..nodes.len().min(2000)];
        // `visibleWhen` drops a child (no space, no gap) outside its window state. Fullscreen
        // enter/exit resizes the window, which re-renders, so no module round trip is needed.
        let fullscreen = std::cell::OnceCell::new();
        let visible = |node: &Value| visible_in(node, || *fullscreen.get_or_init(|| window.is_fullscreen()));
        let filtered: Vec<Value>;
        let nodes = if nodes.iter().any(|node| !visible(node)) {
            filtered = nodes.iter().filter(|node| visible(node)).cloned().collect();
            filtered.as_slice()
        } else {
            nodes
        };
        let stack_absolute = n["type"] == "row" && n["style"]["position"] == "relative";
        let absolute = |node: &Value| node["style"]["position"] == "absolute";
        if self.motion.has_presence(module, path, nodes, window) {
            let mut children = self.presence_children(module, nodes, path, depth, window, cx);
            if stack_absolute {
                children.sort_by_key(|(absolute, _)| *absolute);
            }
            children.into_iter().map(|(_, element)| element).collect()
        } else if stack_absolute && nodes.iter().any(absolute) {
            nodes.iter().filter(|node| !absolute(node)).chain(nodes.iter().filter(|node| absolute(node)))
                .map(|node| self.node(module, node, path, depth, window, cx)).collect()
        } else {
            nodes.iter().map(|node| self.node(module, node, path, depth, window, cx)).collect()
        }
    }

    fn node(&mut self, module: &str, n: &Value, parent: &str, depth: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if !visible_in(n, || window.is_fullscreen()) {
            return div().into_any_element();
        }
        let ty = n["type"].as_str().unwrap_or("");
        let anchor = if ty == "slot" || n["style"]["position"] == "relative" {
            let key = n["key"].as_str().unwrap_or("_");
            Some(self.motion.push_anchor(sid(module, &format!("{parent}/{key}")), window, cx))
        } else {
            None
        };
        let blocks_drag = self.in_title_bar && (blocks_title_bar_drag(ty) || n["action"].is_string());
        if blocks_drag {
            self.in_title_bar = false;
        }
        let mut el = self.motion_node(module, n, parent, depth, window, cx);
        if let Some(anchor) = anchor {
            if self.motion.pop_anchor() {
                el = motion::measure_anchor(el, anchor);
            }
        }
        if blocks_drag {
            self.in_title_bar = true;
            let grow = n["grow"].as_bool().unwrap_or(false);
            // Keep interactive children out of Windows' system drag region.
            el = div().occlude().when(grow, |d| d.flex_1().min_w_0()).when(!grow, |d| d.flex_none()).child(el).into_any_element();
        }
        el
    }

    fn render_node(&mut self, module: &str, n: &Value, parent: &str, depth: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let ty = n.get("type").and_then(|t| t.as_str()).unwrap_or("");
        let key = n.get("key").and_then(|k| k.as_str()).unwrap_or("_");
        let path = format!("{parent}/{key}");
        let s = |k: &str| n.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
        let b = |k: &str| n.get(k).and_then(|v| v.as_bool()).unwrap_or(false);
        let theme_muted = cx.theme().muted_foreground;
        match ty {
            "theme" => { if self.kernel.root_module().as_deref() == Some(module) || (cfg!(feature = "snapshot") && module == "__snapshot") { self.motion.theme(&n["motion"], cx); } self.control_style = n["controls"].clone(); images::application_icon(cx, &n["applicationIcon"]); theme::configure(cx, n, &self.kernel.cfg.data_dir); div().into_any_element() }
            "row" | "column" => {
                let mut d = if ty == "row" { h_flex() } else { v_flex() };
                if ty == "row" {
                    if b("wrap") { d = d.flex_wrap(); }
                    d = match n.get("align").and_then(|a| a.as_str()) {
                        Some("stretch") => d.items_stretch(),
                        Some("start") => d.items_start(),
                        Some("end") => d.items_end(),
                        _ => d.items_center(),
                    };
                }
                d = self.apply_base(d, n, cx).min_w_0();
                let overlays = n["children"].as_array().is_some_and(|children| children.iter().any(|child| {
                    child["style"]["position"] == "absolute"
                }));
                if n["style"]["clip"].as_bool().unwrap_or(!overlays) {
                    d = d.overflow_hidden();
                }
                if let Some(background) = node_paint::ambient(&n["ambient"], sid(module, &path), window, cx) {
                    d = d.child(background);
                }
                if let Some(image) = images::preview(&n["backgroundImage"]) {
                    d = d.relative().child(images::background(image, &n["backgroundImageStyle"]));
                }
                if ty == "column" {
                    d = d.min_h_0();
                }
                if b("scroll") && n["itemHeight"].is_number() {
                    let list = self.lazy_list(module, n, &path, depth, window, cx);
                    return d.child(list).into_any_element();
                }
                let kids = self.children(module, n, &path, depth, window, cx);
                if b("scroll") {
                    let gap = n.get("gap").and_then(|g| g.as_f64()).unwrap_or(0.0) as f32;
                    d = d.child(scroll_chain::viewport(sid(module, &format!("{path}/scroll")), v_flex().w_full().gap(px(gap)).children(kids), window, cx));
                } else {
                    d = d.children(kids);
                }
                self.interactive_container(d, n, module, &path, window, cx)
            }
            "scroll" => {
                let d = self.apply_base(v_flex(), n, cx).min_h_0().min_w_0().overflow_hidden();
                if n["itemHeight"].is_number() {
                    let list = self.lazy_list(module, n, &path, depth, window, cx);
                    return d.child(list).into_any_element();
                }
                let kids = self.children(module, n, &path, depth, window, cx);
                d.child(scroll_chain::viewport(sid(module, &path), v_flex().w_full().children(kids), window, cx)).into_any_element()
            }
            "titleBar" => {
                if self.window_chrome.hides_titlebar(window) {
                    return Empty.into_any_element();
                }
                self.in_title_bar = true;
                let kids = self.children(module, n, &path, depth, window, cx);
                self.in_title_bar = false;
                TitleBar::new()
                    // macOS hides the traffic lights in fullscreen, so reclaim their inset.
                    .when(cfg!(target_os = "macos") && window.is_fullscreen(), |bar| bar.pl_0())
                    .child(h_flex().flex_1().min_w_0().gap_2().px_2().children(kids)).into_any_element()
            }
            "split" => self.render_split(module, n, &path, key, depth, window, cx),
            "dragHandle" => self.render_drag_handle(module, n, &path, key, window, cx),
            "dropZone" => self.render_drop_zone(module, n, &path, key, depth, window, cx),
            "canvas" => self.render_canvas(module, n, &path, key, depth, window, cx),
            "floating" => {
                self.lay.floats.push((module.to_string(), path.clone(), n.clone()));
                div().into_any_element()
            }
            "window" => {
                self.note_window(module, &path, key, n);
                div().into_any_element()
            }
            "tabStrip" => self.tab_strip(module, n, &path, cx),
            "tabs" => {
                let active = s("active");
                let action = s("action");
                let tabs: Vec<(String, String)> = n.get("tabs").and_then(|t| t.as_array()).map(|a| a.iter().map(|t| (t["key"].as_str().unwrap_or("").to_string(), t["label"].as_str().unwrap_or("").to_string())).collect()).unwrap_or_default();
                let inputs = self.module_inputs(module);
                let mut bar = h_flex().gap_1();
                for (tk, label) in tabs {
                    let k = self.kernel.clone();
                    let m = module.to_string();
                    let a = action.clone();
                    let inputs = inputs.clone();
                    let key2 = key.to_string();
                    let mut btn = Button::new(sid(module, &format!("{path}/tab/{tk}"))).label(label).small();
                    btn = if tk == active { btn.primary() } else { btn.ghost() };
                    bar = bar.child(btn.on_click(move |_, _, cx| Self::fire(&k, &m, &inputs, &a, &key2, None, json!(tk), cx)));
                }
                let kids = n.get("children").and_then(|c| c.as_array()).map(Vec::as_slice).unwrap_or(&[]);
                let mut d = self.apply_base(v_flex(), n, cx).child(bar);
                if let Some(c) = kids.iter().find(|c| c.get("key").and_then(|k| k.as_str()) == Some(active.as_str())).or(kids.first()) {
                    let el = self.node(module, c, &path, depth, window, cx);
                    d = d.child(div().flex_1().min_h_0().overflow_hidden().flex().flex_col().child(el));
                }
                d.into_any_element()
            }
            "slot" => {
                let m = s("module");
                let el = self.render_slot(&m, &format!("{module}::{path}"), depth + 1, window, cx);
                self.apply_base(v_flex().flex_1().size_full().min_w_0().min_h_0().overflow_hidden(), n, cx).child(el).into_any_element()
            }
            "label" => {
                let id = sid(module, &path);
                let text = node_motion::label_text(n, id.clone(), window, cx);
                let d = self.apply_base(node_motion::label_style(div(), n, cx, b("wrap")), n, cx);
                if b("selectable") {
                    d.child(SelectableText::new(id, text)).into_any_element()
                } else {
                    node_motion::spaced_label(d, n, text).into_any_element()
                }
            }
            "icon" => {
                let angle = node_motion::rotation(n, sid(module, &path), window, cx);
                self.apply_base(div(), n, cx).child(node_motion::icon(
                    n["svg"].as_str().unwrap_or(""), n["size"].as_f64(), n["color"].as_str(), angle, cx,
                )).into_any_element()
            }
            "button" => {
                let k = self.kernel.clone();
                let m = module.to_string();
                let action = s("action");
                let value = n.get("value").cloned().unwrap_or(Value::Null);
                let inputs = self.module_inputs(module);
                let key2 = key.to_string();
                let text = s("text");
                let mut btn = Button::new(sid(module, &path)).disabled(b("disabled"));
                if !text.is_empty() { btn = btn.label(text); }
                btn = match n.get("variant").and_then(|v| v.as_str()) {
                    Some("primary") => btn.primary(),
                    Some("danger") => btn.danger(),
                    Some("ghost") => btn.ghost(),
                    _ => btn,
                };
                if b("small") {
                    btn = btn.small();
                }
                let icon_size = px(n["iconSize"].as_f64().unwrap_or(16.0).clamp(10.0, 48.0) as f32);
                if let Some(svg) = n["iconSvg"].as_str() {
                    let angle = node_motion::rotation(n, sid(module, &path), window, cx);
                    let mut icon = gpui_component::Icon::default().data(svg.as_bytes()).with_size(icon_size)
                        .rotate(radians(angle.to_radians()));
                    if let Some(color) = n["iconColor"].as_str() { icon = icon.text_color(theme::color(cx, color, cx.theme().foreground)); }
                    btn = btn.icon(icon);
                }
                // Button registers its own hover style; style::apply never adds hover styles (GPUI panics on a second one).
                btn = style::apply(btn, &n["style"], cx);
                if let Some(width) = n["width"].as_f64() { btn = btn.w(px(width as f32)); }
                if let Some(height) = n["height"].as_f64() { btn = btn.h(px(height as f32)); }
                if b("grow") { btn = btn.w_full().min_w_0(); }

                if let Some(tip) = node_motion::tooltip(n) {
                    if let Some(placement) = tip.placement {
                        btn = btn.tooltip_placement(placement);
                    }
                    btn = btn.tooltip_content(move |window, cx| tip.build(window, cx));
                }
                let copy = n["copyText"].as_str().map(str::to_owned);
                let mut wrapper = div().id(sid(module, &format!("{path}/gestures"))).relative();
                if !b("disabled") {
                    for (field, mouse) in [("middleClickAction", MouseButton::Middle), ("contextAction", MouseButton::Right)] {
                        if field == "contextAction" && n["contextMenu"].as_array().map(|items| !items.is_empty()).unwrap_or(false) { continue; }
                        if let Some(secondary) = n[field].as_str().filter(|a| !a.is_empty()) {
                            let (k, m, inputs, key, value, action) = (k.clone(), m.clone(), inputs.clone(), key2.clone(), value.clone(), secondary.to_string());
                            wrapper = wrapper.on_mouse_down(mouse, move |_, window, cx| {
                                window.prevent_default(); cx.stop_propagation();
                                Self::fire(&k, &m, &inputs, &action, &key, None, value.clone(), cx);
                            });
                        }
                    }
                }
                if b("grow") { wrapper = wrapper.flex_1().min_w_0(); }
                let menu_items = n["contextMenu"].as_array().cloned().unwrap_or_default();
                if !menu_items.is_empty() && !b("disabled") {
                    let (k, m, inputs, key) = (k.clone(), m.clone(), inputs.clone(), key2.clone());
                    // The menu is rendered by the native popup layer at the pointer.
                    let button = btn.on_click({
                        let (k, m, inputs, action, key, value, copy) = (k.clone(), m.clone(), inputs.clone(), action.clone(), key.clone(), value.clone(), copy.clone());
                        move |_, _, cx| { if let Some(text) = &copy { cx.write_to_clipboard(ClipboardItem::new_string(text.clone())); } if !action.is_empty() { Self::fire(&k, &m, &inputs, &action, &key, None, value.clone(), cx); } }
                    });
                    let dispatch = tab_strip::MenuDispatch { kernel: k, module: m, inputs, key, row: None };
                    return wrapper.child(button).context_menu(move |menu, window, cx| {
                        dispatch.build(menu, &menu_items, window, cx)
                    }).when_some(motion::transition(&n["menuTransition"]), |menu, transition| menu.surface_transition(transition))
                        .into_any_element();
                }
                let double_action = s("doubleClickAction");
                let button = btn.on_click(move |event, _, cx| {
                    if let Some(text) = &copy {
                        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                    }
                    let action = if event.click_count() >= 2 && !double_action.is_empty() { &double_action } else { &action };
                    if !action.is_empty() {
                        Self::fire(&k, &m, &inputs, action, &key2, None, value.clone(), cx);
                    }
                }).into_any_element();
                if let Some(badge) = n["badge"].as_str().filter(|s| !s.is_empty()) {
                    wrapper.child(button).child(div().absolute().top_0().right_0().min_w(px(16.0)).h(px(16.0)).px(px(3.0)).rounded_full().bg(cx.theme().primary).text_color(cx.theme().primary_foreground).text_size(px(10.0)).line_height(px(16.0)).text_center().child(badge.to_string())).into_any_element()
                } else if !s("middleClickAction").is_empty() || !s("contextAction").is_empty() { wrapper.child(button).into_any_element() }
                else { button }
            }
            "dropdown" => {
                let k = self.kernel.clone();
                let m = module.to_string();
                let action = s("action");
                let key2 = key.to_string();
                let inputs = self.module_inputs(module);
                let mut trigger = Button::new(sid(module, &format!("{path}/trigger"))).label(s("text")).small().disabled(b("disabled"));
                trigger = match n["variant"].as_str() {
                    Some("ghost") => trigger.ghost(),
                    Some("primary") => trigger.primary(),
                    Some("danger") => trigger.danger(),
                    _ => trigger,
                };
                if let Some(tooltip) = n["tooltip"].as_str() { trigger = trigger.tooltip(tooltip.to_string()); }
                if let Some(svg) = n["iconSvg"].as_str() {
                    trigger = trigger.icon(gpui_component::Icon::default().data(svg.as_bytes()).with_size(px(16.0)));
                }
                trigger = style::apply(trigger, &n["style"], cx);
                let weak = cx.entity().downgrade();
                let module = module.to_string();
                let node = n.clone();
                let width = n["menuWidth"].as_f64().unwrap_or(440.0).clamp(200.0, 1000.0) as f32;
                let max_height = n["maxHeight"].as_f64().unwrap_or(520.0).clamp(100.0, 1000.0) as f32;
                let exit_node = n.clone();
                gpui_component::popover::Popover::new(sid(&module, &path)).open(b("open"))
                    .when_some(motion::transition(&n["transition"]), |popup, transition| popup.surface_transition(transition))
                    .exit_content(move |window, cx| {
                        v_flex().w(px(width.min((f32::from(window.viewport_size().width) - 24.0).max(160.0))))
                            .max_h(px(max_height)).gap_2().overflow_hidden()
                            .children(motion::passive_children(&exit_node, cx)).into_any_element()
                    })
                    .trigger(trigger)
                    .on_open_change(move |open, _, cx| Self::fire(&k, &m, &inputs, &action, &key2, None, json!(*open), cx))
                    .content(move |_, window, cx| {
                        weak.update(cx, |shell, cx| {
                            // Resolve the latest module tree: filtering and async results must update an open popup.
                            let latest = shell.trees.get(&module).and_then(|tree| find_ui_node(tree, node["key"].as_str().unwrap_or("_"))).cloned().unwrap_or_else(|| node.clone());
                            let kids = shell.children(&module, &latest, &path, depth, window, cx);
                            v_flex().w(px(width.min((f32::from(window.viewport_size().width) - 24.0).max(160.0)))).max_h(px(max_height)).gap_2().overflow_hidden().children(kids).into_any_element()
                        }).unwrap_or_else(|_| div().into_any_element())
                    }).into_any_element()
            }
            "imagePicker" => {
                let k = self.kernel.clone();
                let m = module.to_string();
                let action = s("action");
                let key2 = key.to_string();
                let inputs = self.module_inputs(module);
                let limits = images::Limits::from_node(n);
                                let prompt: SharedString = n["dialogTitle"].as_str().unwrap_or("Choose pictures").to_string().into();
                let mut btn = Button::new(sid(module, &path)).disabled(b("disabled"));
                if let Some(svg) = n["iconSvg"].as_str() {
                    btn = btn.icon(gpui_component::Icon::default().data(svg.as_bytes()).with_size(px(n["iconSize"].as_f64().unwrap_or(16.0).clamp(10.0, 48.0) as f32)));
                }
                if let Some(t) = n["text"].as_str().filter(|t| !t.is_empty()) { btn = btn.label(t.to_string()); }
                if let Some(t) = n["tooltip"].as_str() { btn = btn.tooltip(t.to_string()); }
                style::apply(btn, &n["style"], cx)
                    .on_click(move |_, _, cx| {
                        let rx = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: limits.max_files > 1, prompt: Some(prompt.clone()) });
                        let (k, m, action, key2, inputs) = (k.clone(), m.clone(), action.clone(), key2.clone(), inputs.clone());
                        cx.spawn(async move |cx| {
                            if let Some(paths) = rx.await.ok().and_then(|r| r.ok()).flatten() {
                                let value = cx.background_executor().spawn(async move { images::files(&paths, limits) }).await;
                                let _ = cx.update(|cx| Self::fire(&k, &m, &inputs, &action, &key2, None, value, cx));
                            }
                        }).detach();
                    }).into_any_element()
            }
            "image" => {
                if let Some(image) = images::preview(&n["image"]) {
                    self.apply_base(div(), n, cx).child(img(image).size_full().object_fit(ObjectFit::Contain)).into_any_element()
                } else { div().text_xs().child("Picture unavailable").into_any_element() }
            }
            "textInput" => {
                let ik = (module.to_string(), key.to_string());
                let multiline = b("multiline");
                let value = n.get("value").and_then(|v| v.as_str()).map(|s| s.to_string());
                self.ensure_input_slot(module, key, n, window, cx);
                // A module may (re)set an input's value by changing `value` (e.g. clear after send).
                let slot = self.inputs.get_mut(&ik).unwrap();
                if value.is_some() && value != slot.applied {
                    let v = value.clone().unwrap();
                    if let Some(i) = slot.echoes.iter().position(|e| *e == v) {
                        // The module is echoing text the user typed; the field already shows it (or newer text).
                        slot.echoes.drain(..=i);
                    } else {
                        slot.echoes.clear();
                        match &slot.input {
                            AnyInput::Line(e) => e.update(cx, |st, cx| st.set_value(v.clone(), window, cx)),
                            AnyInput::Area(e) => e.update(cx, |st, cx| st.set_value(v.clone(), window, cx)),
                        }
                    }
                    slot.applied = value.clone();
                }
                let line = match &slot.input { AnyInput::Line(e) => Some(e.clone()), AnyInput::Area(_) => None };
                let area = match &slot.input { AnyInput::Area(e) => Some(e.clone()), AnyInput::Line(_) => None };
                let area2 = area.clone();
                let el = match &slot.input {
                    AnyInput::Line(e) => {
                        let bg = if b("bare") { gpui_kit::transparent_black() } else { n["style"]["background"].as_str().map(|c| theme::color(cx, c, cx.theme().background)).unwrap_or_else(|| theme::color(cx, "field", cx.theme().background)) };
                        Input::new(e).small().bg(bg).when_some(n["height"].as_f64(), |input, height| Styled::h(input, px(height.clamp(20.0, 80.0) as f32)))
                            .when_some(n["prefixSvg"].as_str(), |input, svg| input.prefix(gpui_component::Icon::default().data(svg.as_bytes()).with_size(px(16.0))))
                            // `bare`: no field chrome; the module draws the surrounding surface.
                            .when(b("bare"), |input| input.appearance(false))
                            .disabled(b("disabled")).into_any_element()
                    }
                    AnyInput::Area(e) => {
                        let bg = n["style"]["background"].as_str().map(|c| theme::color(cx, c, cx.theme().background)).unwrap_or(cx.theme().background);
                        let row_h = n["rowHeight"].as_f64().unwrap_or(20.0).clamp(12.0, 48.0) as f32;
                        let family = if n["style"]["font"].as_str() == Some("mono") { cx.theme().mono_font_family.clone() } else { cx.theme().font_family.clone() };
                        Textarea::new(e).text_sm().font_family(family).bg(bg).disabled(b("disabled"))
                            .h(px(n.get("rows").and_then(|r| r.as_f64()).unwrap_or(3.0).clamp(1.0, 40.0) as f32 * row_h + 12.0)).when(b("fillHeight"), |area| area.h_full()).into_any_element()
                    }
                };
                let k = self.kernel.clone();
                let m = module.to_string();
                let inputs = self.module_inputs(module);
                let key2 = key.to_string();
                let paste = n.get("pasteImageAction").and_then(|v| v.as_str()).map(str::to_owned);
                let cancel = n["cancelAction"].as_str().filter(|a| !a.is_empty()).map(str::to_owned);
                let paste_limits = images::Limits::from_node(n);
                let (k2, m2, inputs2, key3, paste2) = (k.clone(), m.clone(), inputs.clone(), key2.clone(), paste.clone());
                // Single-line fields ignore Up/Down upstream; follow the macOS convention of jumping
                // to the start/end of the text (Home/End semantics elsewhere are unchanged).
                let line2 = line.clone();
                self.apply_base(div(), n, cx)
                    // apply_base treats explicit heights as fixed flex items. A single-line
                    // input's height is its cross axis in a toolbar; retain horizontal growth.
                    .when(!multiline && b("grow"), |d| d.flex_1())
                    .when(!multiline, |d| d.flex_shrink_0())
                    .when_some(line, |d, e| d.capture_action(move |_: &gpui_component::input::MoveUp, _, cx| {
                        e.update(cx, |st, cx| st.set_selected_range(0..0, cx));
                        cx.stop_propagation();
                    }))
                    .when_some(line2, |d, e| d.capture_action(move |_: &gpui_component::input::MoveDown, _, cx| {
                        e.update(cx, |st, cx| { let end = st.value().len(); st.set_selected_range(end..end, cx) });
                        cx.stop_propagation();
                    }))
                    // Multi-line: let the area move by a row first; if the caret did not move it was
                    // already on the first/last visual row, so jump to the start/end (macOS behaviour).
                    .when_some(area, |d, e| d.capture_action(move |_: &gpui_component::input::MoveUp, _, cx| {
                        let (before, empty) = { let st = e.read(cx); (st.cursor(), st.selected_range().is_empty()) };
                        let e = e.clone();
                        cx.defer(move |cx| e.update(cx, |st, cx| if empty && st.cursor() == before && before != 0 { st.set_selected_range(0..0, cx) }));
                    }))
                    .when_some(area2, |d, e| d.capture_action(move |_: &gpui_component::input::MoveDown, _, cx| {
                        let (before, empty) = { let st = e.read(cx); (st.cursor(), st.selected_range().is_empty()) };
                        let e = e.clone();
                        cx.defer(move |cx| e.update(cx, |st, cx| { let end = st.value().len(); if empty && st.cursor() == before && before != end { st.set_selected_range(end..end, cx) } }));
                    }))
                    .capture_key_down(move |ev, window, cx| {
                        if ev.keystroke.key == "escape" {
                            if let Some(action) = &cancel {
                                Self::fire(&k, &m, &inputs, action, &key2, None, Value::Null, cx);
                                cx.stop_propagation(); window.prevent_default();
                                return;
                            }
                        }
                        if (ev.keystroke.modifiers.control || ev.keystroke.modifiers.platform) && ev.keystroke.key == "v" {
                            if let Some(action) = &paste {
                                if let Some(value) = cx.read_from_clipboard().and_then(|c| images::clipboard(c, paste_limits)) {
                                    Self::fire(&k, &m, &inputs, action, &key2, None, value, cx);
                                    cx.stop_propagation(); window.prevent_default();
                                }
                            }
                        }
                    })
                    .capture_action(move |_: &gpui_component::input::Paste, _, cx| {
                        if let Some(action) = &paste2 {
                            if let Some(value) = cx.read_from_clipboard().and_then(|c| images::clipboard(c, paste_limits)) {
                                Self::fire(&k2, &m2, &inputs2, action, &key3, None, value, cx);
                                cx.stop_propagation();
                            }
                        }
                    }).child(el).into_any_element()
            }
            "select" => {
                let options: Vec<(String, String, bool)> = n.get("options").and_then(|o| o.as_array()).map(|a| a.iter().map(|o| (o["value"].as_str().unwrap_or("").to_string(), o["label"].as_str().unwrap_or("").to_string(), o["disabled"].as_bool().unwrap_or(false))).collect()).unwrap_or_default();
                let value = n.get("value").and_then(|v| v.as_str()).map(|s| s.to_string());
                let current = options.iter().find(|o| Some(&o.0) == value.as_ref()).map(|o| o.1.clone()).unwrap_or_else(|| s("placeholder"));
                let label = n.get("label").and_then(|l| l.as_str()).map(|l| format!("{l}: ")).unwrap_or_default();
                let disabled = b("disabled") || options.is_empty();
                let reason = n.get("disabledReason").and_then(|r| r.as_str()).map(|s| s.to_string());
                let k = self.kernel.clone();
                let m = module.to_string();
                let action = s("action");
                let inputs = self.module_inputs(module);
                let key2 = key.to_string();
                let mut btn = Button::new(sid(module, &path)).label(format!("{label}{current} ▾")).small().disabled(disabled);
                btn = style::apply(btn, &n["buttonStyle"], cx);
                if let Some(r) = reason.clone().filter(|_| disabled) {
                    btn = btn.tooltip(r);
                }
                let el = if disabled {
                    btn.into_any_element()
                } else {
                    let exit_options = options.clone();
                    btn.dropdown_menu(move |mut menu, _, _| {
                        for (v, l, dis) in options.iter().cloned() {
                            let k = k.clone();
                            let m = m.clone();
                            let a = action.clone();
                            let inputs = inputs.clone();
                            let key3 = key2.clone();
                            let checked = Some(&v) == value.as_ref();
                            menu = menu.item(PopupMenuItem::new(l).checked(checked).disabled(dis).on_click(move |_, _, cx| {
                                Self::fire(&k, &m, &inputs, &a, &key3, None, json!(v.clone()), cx);
                            }));
                        }
                        menu
                    })
                    .when_some(motion::transition(&n["transition"]), |menu, transition| menu.surface_transition(transition))
                    .exit_content(move |_, cx| motion::passive_menu(exit_options.iter().map(|(_, label, _)| label.as_str()), cx))
                    .into_any_element()
                };
                self.apply_base(div(), n, cx).child(el).into_any_element()
            }
            "choice" => {
                let k = self.kernel.clone();
                let m = module.to_string();
                let inputs = self.module_inputs(module);
                let action = s("action");
                let key2 = key.to_string();
                let value = n["value"].clone();
                let selected = b("selected");
                let (text_c, muted_c, accent_c) = (theme::color(cx, "text", cx.theme().foreground), theme::color(cx, "muted", theme_muted), theme::color(cx, "primary", cx.theme().primary));
                let (sel_bg, base_bg, border_c) = (theme::color(cx, "selection", cx.theme().list_active), theme::color(cx, "surface", cx.theme().background), theme::color(cx, "border", cx.theme().border));
                let mut content = v_flex().gap(px(4.0)).flex_1().min_w_0()
                    .child(div().text_sm().font_weight(FontWeight::MEDIUM).overflow_hidden().whitespace_nowrap().text_ellipsis().child(s("text")));
                if !s("description").is_empty() { content = content.child(div().text_xs().text_color(muted_c).child(s("description"))); }
                let mark = n["mark"].as_str().unwrap_or("✓").to_string();
                let btn = Button::new(sid(module, &path)).disabled(b("disabled")).ghost().w_full().h_auto().px_3().py_2().rounded(px(7.0)).justify_start().text_color(text_c)
                    .bg(if selected { sel_bg } else { base_bg }).border_1().border_color(if selected { border_c } else { base_bg })
                    .child(h_flex().gap_3().w_full().min_w_0().child(content)
                        .child(div().w(px(18.0)).flex_shrink_0().text_color(accent_c).child(if selected { mark } else { String::new() })));
                style::apply(btn, &n["style"], cx)
                    .on_click(move |_, _, cx| Self::fire(&k, &m, &inputs, &action, &key2, None, value.clone(), cx))
                    .into_any_element()
            }
            "switch" => {
                let k = self.kernel.clone();
                let m = module.to_string();
                let action = s("action");
                let inputs = self.module_inputs(module);
                let key2 = key.to_string();
                self.apply_base(h_flex().gap_2().h(px(32.0)).text_sm().text_color(theme::color(cx, "muted", theme_muted)), n, cx)
                    .child(s("label"))
                    .child(gpui_component::switch::Switch::new(sid(module, &path)).checked(b("checked")).disabled(b("disabled")).color(theme::color(cx, n["accent"].as_str().unwrap_or("primary"), cx.theme().primary))
                        .tooltip(s("tooltip"))
                        .on_change(move |v, _, cx| Self::fire(&k, &m, &inputs, &action, &key2, None, json!(*v), cx)))
                    .into_any_element()
            }
            "popover" => {
                self.queue_popover(module, &path, n, window, cx);
                Empty.into_any_element()
            }
            "toggle" => {
                let k = self.kernel.clone();
                let m = module.to_string();
                let action = s("action");
                let inputs = self.module_inputs(module);
                let key2 = key.to_string();
                let checked = b("checked");
                Checkbox::new(sid(module, &path)).label(s("label")).checked(checked).disabled(b("disabled"))
                    .on_click(move |v, _, cx| Self::fire(&k, &m, &inputs, &action, &key2, None, json!(*v), cx))
                    .into_any_element()
            }
            "tree" => self.cached_tree(module, n, &path, window, cx),
            "status" => {
                let color = match n.get("level").and_then(|l| l.as_str()) {
                    Some("error") => cx.theme().danger,
                    Some("warn") => cx.theme().warning,
                    Some("success") => cx.theme().success,
                    _ => cx.theme().info,
                };
                self.apply_base(div(), n, cx).px_2().py_1().rounded(px(4.0)).text_xs().bg(color.opacity(0.12)).text_color(color).child(s("text")).into_any_element()
            }
            "progress" => self.render_progress(n, sid(module, &path), window, cx),
            "meter" => self.apply_base(div(), n, cx)
                .child(node_paint::meter(n, sid(module, &path), window, cx)).into_any_element(),
            "spinner" => self.apply_base(div(), n, cx)
                .child(node_paint::spinner(n, sid(module, &path), window, cx)).into_any_element(),
            "ring" => self.apply_base(div(), n, cx)
                .child(node_paint::ring(n, sid(module, &path), window, cx)).into_any_element(),
            "markdown" => {
                // Inline text (e.g. a chat message) or a kernel document handle (large files).
                let inline = n["text"].as_str().map(str::to_owned);
                let text = match &inline {
                    Some(t) => t.clone(),
                    None => n["document"].as_str().and_then(|h| self.kernel.handles.get_kernel::<Document>(h, "document")).map(|d| d.text.clone()).unwrap_or_default(),
                };
                let content_id = if inline.is_some() { format!("{path}/inline") } else { format!("{path}/content/{}", s("document")) };
                let mut view = self.markdown_links(TextView::markdown(sid(module, &content_id), text), module, key, &s("linkAction"));
                let mut text_style = TextViewStyle::default();
                if let Some(gap) = n["paragraphGap"].as_f64() {
                    text_style = text_style.paragraph_gap(rems(gap.clamp(0.0, 4.0) as f32));
                }
                if n["codeBlockStyle"].is_object() {
                    text_style = text_style.code_block(style::apply(StyleRefinement::default(), &n["codeBlockStyle"], cx));
                }
                view = view.style(text_style);
                if b("inline") {
                    let lh = n["lineHeight"].as_f64().unwrap_or(18.0).clamp(10.0, 64.0) as f32;
                    return self.apply_base(div(), n, cx).w_full().min_w_0().overflow_hidden()
                        .child(view.selectable(true).line_height(px(lh)).w_full().min_w_0().overflow_hidden().text_sm()).into_any_element();
                }
                self.apply_base(v_flex(), n, cx).min_w_0().min_h_0().overflow_hidden()
                    .child(div().id(sid(module, &path)).flex_1().min_h_0().w_full().overflow_y_scroll()
                        .child(div().w_full().min_w_0().p_3().text_color(cx.theme().foreground)
                            .child(view.selectable(true).w_full().min_w_0().text_sm())))
                    .into_any_element()
            }
            "codeViewer" => {
                let doc_h = n.get("document").and_then(|d| d.as_str()).map(|s| s.to_string());
                let placeholder = s("placeholder");
                let body = match doc_h.and_then(|h| self.kernel.handles.get_kernel::<Document>(&h, "document").map(|d| (h, d))) {
                    Some((h, doc)) => {
                        let entry = self.editors.entry(h.clone()).or_insert_with(|| {
                            let lang = doc.language.clone();
                            let text = doc.text.clone();
                            (cx.new(|cx| EditorState::new(window, cx).language(lang).line_number(true).default_value(text)), Instant::now())
                        });
                        entry.1 = Instant::now();
                        let st = entry.0.clone();
                        let language = n["language"].as_str().unwrap_or(&doc.language).to_string();
                        let query = editor::register_highlights(&language, n["highlightQuery"].as_str());
                        // Semantic name refinements update in place; the highlighter reads them on paint.
                        let names = {
                            let entry = self.editor_names.entry(h.clone()).or_insert_with(|| (Value::Null, Default::default()));
                            if entry.0 != n["nameCaptures"] {
                                entry.0 = n["nameCaptures"].clone();
                                *entry.1.borrow_mut() = editor::parse_name_captures(&n["nameCaptures"]);
                                st.update(cx, |_, cx| cx.notify());
                            }
                            entry.1.clone()
                        };
                        let named = !names.borrow().is_empty();
                        // Reconfigure when the grammar, lexical rules, query, names or scheme decoration changes.
                        let syntax = json!({"language": language, "rules": n["syntaxRules"], "decorated": editor::overlay_state().1, "query": query, "named": named});
                        let previous = self.editor_syntax.get(&h);
                        if previous.map(|v| (&v["language"], &v["rules"], &v["decorated"], &v["query"], &v["named"])) != Some((&syntax["language"], &syntax["rules"], &syntax["decorated"], &syntax["query"], &syntax["named"])) {
                            let overridden = previous.is_some_and(|v| v["overridden"].as_bool().unwrap_or(false));
                            let installed = st.update(cx, |state, cx| editor::configure_syntax(state, &language, n["syntaxRules"].clone(), names.clone(), overridden, cx));
                            let mut syntax = syntax; syntax["overridden"] = json!(installed);
                            self.editor_syntax.insert(h.clone(), syntax);
                        }
                        // Soft wrap is a module preference (default on, matching the editor's default).
                        let wrap = n["softWrap"].as_bool().unwrap_or(true);
                        if self.editor_wrap.get(&h) != Some(&wrap) {
                            st.update(cx, |state, cx| state.set_soft_wrap(wrap, window, cx));
                            self.editor_wrap.insert(h.clone(), wrap);
                        }
                        let resolve = s("completionResolveMethod");
                        let signature_method = s("signatureMethod");
                        if b("editable") && (!resolve.is_empty() || !signature_method.is_empty()) {
                            if !self.editor_assist.contains_key(&h) {
                                let (h2, h3) = (h.clone(), h.clone());
                                let changed = cx.subscribe_in(&st, window, move |this: &mut Shell, st, ev: &InputEvent, window, cx| {
                                    if matches!(ev, InputEvent::Change) { this.editor_changed(&h2, st, window, cx); }
                                });
                                // While hints are shown, follow the caret: re-render to reposition, close when it leaves the call.
                                let moved = cx.observe(&st, move |this: &mut Shell, st, cx| {
                                    let Some(assist) = this.editor_assist.get_mut(&h3) else { return };
                                    let cursor = st.read(cx).cursor();
                                    if cursor == assist.signature_cursor { return; }
                                    assist.signature_cursor = cursor;
                                    let had_signature = assist.signature.is_some();
                                    if assist.signature.as_ref().is_some_and(|(_, anchor)| cursor < *anchor) {
                                        assist.signature = None; assist.signature_pending = false; assist.seq += 1;
                                    }
                                    this.refresh_signature(&h3, &st, cx);
                                    if had_signature { cx.notify(); }
                                });
                                self.editor_assist.insert(h.clone(), EditorAssist {
                                    module: String::new(), args: Value::Null, resolve: String::new(), signature_method: String::new(), triggers: vec![],
                                    prev: st.read(cx).value().to_string(), offered: std::rc::Rc::new(std::cell::RefCell::new(None)), signature: None, signature_pending: false, signature_cursor: st.read(cx).cursor(), seq: 0, _subs: vec![changed, moved],
                                });
                            }
                            let assist = self.editor_assist.get_mut(&h).unwrap();
                            assist.module = module.to_string(); assist.args = n["definitionArgs"].clone(); assist.resolve = resolve; assist.signature_method = signature_method;
                            assist.triggers = n["signatureTriggers"].as_array().map(|t| t.iter().filter_map(|s| s.as_str().map(str::to_owned)).collect()).unwrap_or_else(|| vec!["(".into(), ",".into()]);
                        } else { self.editor_assist.remove(&h); }
                        let offered = self.editor_assist.get(&h).filter(|a| !a.resolve.is_empty()).map(|a| a.offered.clone());
                        let provider = n["definitionMethod"].as_str().filter(|m| !m.is_empty()).map(|method| std::rc::Rc::new(editor::ModuleDefinitions {
                            kernel: self.kernel.clone(), module: module.to_string(), method: method.to_string(),
                            args: n["definitionArgs"].clone(), document: h.clone(),
                        }) as std::rc::Rc<dyn gpui_component::input::DefinitionProvider>);
                        let intelligence = |field: &str| n[field].as_str().filter(|m| !m.is_empty()).map(|method| std::rc::Rc::new(editor::ModuleIntelligence {
                            kernel: self.kernel.clone(), module: module.to_string(), method: method.to_string(),
                            args: n["definitionArgs"].clone(), document: h.clone(),
                            triggers: n["completionTriggers"].as_array().map(|items| items.iter().filter_map(|s| s.as_str().map(str::to_owned)).collect()).unwrap_or_default(),
                            offered: offered.clone(),
                        }));
                        let has_hover_action = n["hoverAction"].as_str().is_some_and(|action| !action.is_empty());
                        let hover = if has_hover_action { None } else {
                            intelligence("hoverMethod").map(|p| p as std::rc::Rc<dyn gpui_component::input::HoverProvider>)
                        };
                        let completion = intelligence("completionMethod").map(|p| p as std::rc::Rc<dyn gpui_component::input::CompletionProvider>);
                        let action = s("openLocationAction");
                        let show_document = if action.is_empty() { None } else {
                            let (kernel, module, key, document) = (self.kernel.clone(), module.to_string(), key.to_string(), h.clone());
                            Some(std::rc::Rc::new(move |params: &lsp_types::ShowDocumentParams, _: &mut Window, _: &mut App| {
                                kernel.ui_event(&module, json!({"action": action, "key": key, "value": {"document": document, "uri": params.uri, "selection": params.selection}, "inputs": {}}));
                                true
                            }) as gpui_component::input::ShowDocumentHandler)
                        };
                        let menu = &n["completionMenu"];
                        let menu_px = |key: &str, default: f32, max: f64| menu[key].as_f64().filter(|v| v.is_finite()).map(|v| px(v.clamp(80.0, max) as f32)).unwrap_or(px(default));
                        let menu_options = gpui_component::input::CompletionMenuOptions { max_width: menu_px("width", 320.0, 1600.0), min_width: menu_px("minWidth", 120.0, 1600.0), max_height: menu_px("maxHeight", 240.0, 1200.0) };
                        st.update(cx, |state, cx| { state.lsp_mut().definition_provider = provider; if has_hover_action && state.lsp_mut().hover_provider.is_some() { state.clear_hover_state(cx); }
                            state.lsp_mut().hover_provider = hover; state.lsp_mut().completion_provider = completion; state.lsp_mut().show_document = show_document; state.lsp_mut().completion_menu = menu_options; });
                        if let Some(reveal_key) = n["reveal"]["key"].as_str() {
                            if self.editor_reveal.get(&h).map(|s| s.as_str()) != Some(reveal_key) {
                                let line = n["reveal"]["line"].as_u64().unwrap_or(0).min(u32::MAX as u64) as u32;
                                let character = n["reveal"]["character"].as_u64().unwrap_or(0).min(u32::MAX as u64) as u32;
                                st.update(cx, |state, cx| state.set_cursor_position(editor::native_position(&state.value().to_string(), line, character), window, cx));
                                self.editor_reveal.insert(h.clone(), reveal_key.to_string());
                            }
                        }
                        if let (Some(search_key), Some(query)) = (n["search"]["key"].as_str(), n["search"]["query"].as_str()) {
                            if self.editor_search.get(&h).map(String::as_str) != Some(search_key) {
                                st.update(cx, |state, cx| state.open_search_with_query(query, cx));
                                self.editor_search.insert(h.clone(), search_key.to_string());
                            }
                        }
                        let editable = b("editable");
                        let change = s("changeAction");
                        if editable && !change.is_empty() {
                            let debounce = n["changeDebounceMs"].as_u64().unwrap_or(400).clamp(0, 10_000);
                            self.editor_bind.insert(h.clone(), (module.to_string(), key.to_string(), change, debounce));
                            if !self.editor_subs.contains_key(&h) {
                                let h2 = h.clone();
                                let sub = cx.subscribe_in(&st, window, move |this: &mut Shell, st, ev: &InputEvent, _w, cx| {
                                    if !matches!(ev, InputEvent::Change) { return; }
                                    let seq = { let c = this.editor_seq.entry(h2.clone()).or_insert(0); *c += 1; *c };
                                    let Some((_, _, _, ms)) = this.editor_bind.get(&h2).cloned() else { return; };
                                    let (h3, st) = (h2.clone(), st.clone());
                                    cx.spawn(async move |this, cx| {
                                        if ms > 0 { cx.background_executor().timer(Duration::from_millis(ms)).await; }
                                        let _ = this.update(cx, |this: &mut Shell, cx| {
                                            if this.editor_seq.get(&h3) != Some(&seq) { return; }
                                            let Some((m, k, a, _)) = this.editor_bind.get(&h3).cloned() else { return; };
                                            let text = st.read(cx).value().to_string();
                                            let inputs = this.module_inputs(&m);
                                            Shell::fire(&this.kernel, &m, &inputs, &a, &k, None, json!({"document": h3, "text": text}), cx);
                                        });
                                    }).detach();
                                });
                                self.editor_subs.insert(h.clone(), sub);
                            }
                        } else {
                            self.editor_bind.remove(&h);
                        }
                        let editor_el = self.editor_views.entry(h.clone()).or_insert_with(|| {
                            cx.new(|cx| editor::EditorView::new(st.clone(), editable, n["font"].clone(), cx))
                        }).clone();
                        editor_el.update(cx, |view, cx| view.configure(editable, &n["font"], &n["contextMenu"], cx));
                        let hints = self.editor_assist.get(&h).and_then(|a| a.signature.as_ref()).and_then(|(help, _)| self.signature_popup(help, &st, cx));
                        let dismiss_hints = { let h = h.clone(); cx.listener(move |this: &mut Shell, ev: &KeyDownEvent, _, cx| {
                            if ev.keystroke.key == "escape" { if let Some(a) = this.editor_assist.get_mut(&h) { a.seq += 1; a.signature_pending = false; if a.signature.take().is_some() { cx.notify(); } } }
                        }) };
                        let markers = editor::line_markers(&n["lineMarkers"], |c| Some(theme::color(cx, c, theme_muted)));
                        // Module context menu items fire their action with the selection at click time.
                        let on_menu = {
                            let (k, m, key2, menu_state, document) = (self.kernel.clone(), module.to_string(), key.to_string(), st.clone(), h.clone());
                            let inputs = self.module_inputs(module);
                            move |item: &editor::EditorMenuAction, _: &mut Window, cx: &mut App| {
                                if item.action.is_empty() { return; }
                                let selection = editor::selection_positions(menu_state.read(cx));
                                Self::fire(&k, &m, &inputs, &item.action, &key2, None, json!({"document": document, "value": item.value, "selection": selection}), cx);
                            }
                        };
                        let gutter = editor::gutter_markers(&n["gutterMarkers"], |c| theme::color(cx, c, theme_muted));
                        let ghost = n["gutterHoverIconSvg"].as_str().and_then(|svg| editor::gutter_icon(svg, theme_muted.opacity(0.35)));
                        let actions = [s("gutterMarkerAction"), s("gutterClickAction"), s("gutterContextAction")];
                        let tooltip = n["gutterTooltip"].as_str().filter(|text| !text.is_empty()
                            && (!gutter.is_empty() || !actions[1].is_empty() || !actions[2].is_empty()))
                            .map(|text| (sid(module, &format!("{path}/gutter")), text.to_owned()));
                        let (k, m, gutter_key, document) = (self.kernel.clone(), module.to_string(), key.to_string(), h.clone());
                        let inputs = self.module_inputs(module);
                        editor_el.update(cx, |view, cx| view.configure_gutter(gutter, ghost, actions, tooltip, move |action, line, marker, y, anchor, cx| {
                            Self::fire(&k, &m, &inputs, action, &gutter_key, None, json!({"line": line, "marker": marker, "y": f32::from(y), "document": document,
                                "anchor": {"x": f32::from(anchor.x), "y": f32::from(anchor.y)}}), cx);
                        }, cx));
                        let mut surface = div().relative().size_full().capture_key_down(dismiss_hints).on_action(on_menu).child(editor_el).children(hints);
                        let highlights = editor::line_highlights(&n["lineHighlights"], |c| theme::color(cx, c, theme_muted));
                        if !highlights.is_empty() {
                            // Translucent full-line tints over the text; no hitbox, so input passes through.
                            let (paint_state, highlights) = (st.clone(), std::rc::Rc::new(highlights));
                            surface = surface.child(div().absolute().top_0().left_0().size_full().child(canvas(|_, _, _| (), move |bounds, _, window, cx| {
                                let state = paint_state.read(cx);
                                window.with_content_mask(Some(ContentMask { bounds }), |window| {
                                    for (top, bottom, color) in editor::highlight_bands(state, &highlights) {
                                        window.paint_quad(fill(Bounds::new(point(bounds.left(), top), size(bounds.size.width, bottom - top)), color));
                                    }
                                });
                            }).size_full()));
                        }
                        let annotations = editor::line_annotations(&n["lineAnnotations"], |c| Some(theme::color(cx, c, theme_muted)));
                        if !annotations.is_empty() {
                            // Painted over the editor (no hitbox, so input passes through), after the
                            // line's text, in the code font at a smaller size and module-chosen tone.
                            let font_size = n["font"]["size"].as_f64().filter(|v| v.is_finite()).map(|v| px(v.clamp(8.0, 40.0) as f32)).unwrap_or(cx.theme().mono_font_size);
                            let scale = n["lineAnnotationScale"].as_f64().filter(|v| v.is_finite()).unwrap_or(0.9).clamp(0.5, 1.2) as f32;
                            let family = n["font"]["family"].as_str().map(str::trim).filter(|f| !f.is_empty() && f.len() <= 128).map(|f| SharedString::from(f.to_owned())).unwrap_or(cx.theme().mono_font_family.clone());
                            let base = theme_muted.opacity(n["lineAnnotationOpacity"].as_f64().filter(|v| v.is_finite()).unwrap_or(0.65).clamp(0.1, 1.0) as f32);
                            let (paint_state, annotations) = (st.clone(), std::rc::Rc::new(annotations));
                            surface = surface.child(div().absolute().top_0().left_0().size_full().child(canvas(|_, _, _| (), move |bounds, _, window, cx| {
                                let state = paint_state.read(cx);
                                let Some(line_height) = state.line_height() else { return };
                                let origins = editor::annotation_origins(state, &annotations);
                                let size = font_size * scale;
                                let font = Font { family: family.clone(), ..Default::default() };
                                window.with_content_mask(Some(ContentMask { bounds }), |window| {
                                    for (origin, i) in origins {
                                        if origin.y + line_height < bounds.top() || origin.y > bounds.bottom() || origin.x > bounds.right() { continue; }
                                        let a = &annotations[i];
                                        let run = TextRun { len: a.text.len(), font: font.clone(), color: a.color.unwrap_or(base), background_color: None, underline: None, strikethrough: None };
                                        let shaped = window.text_system().shape_line(a.text.clone(), size, &[run], None);
                                        let _ = shaped.paint(point(origin.x + font_size * 2.0, origin.y), line_height, TextAlign::Left, None, window, cx);
                                    }
                                });
                            }).size_full()));
                        }
                        let surface = self.editor_hover(surface, &st, module, key, &path, &h, n, depth, window, cx);
                        if markers.is_empty() { surface.into_any_element() } else {
                            // Marker strip over the gutter's left edge, positioned from the editor's
                            // own layout so it follows scrolling, folding and soft wrap.
                            let width = n["lineMarkerWidth"].as_f64().unwrap_or(3.0).clamp(1.0, 12.0) as f32;
                            let markers = std::rc::Rc::new(markers);
                            let (paint_state, paint_markers) = (st.clone(), markers.clone());
                            let strip = canvas(|_, _, _| (), move |bounds, _, window, cx| {
                                for (top, bottom, i) in editor::marker_spans(paint_state.read(cx), &paint_markers) {
                                    let (top, bottom) = (top.max(bounds.top()), bottom.min(bounds.bottom()));
                                    if bottom <= top { continue; }
                                    let deleted = paint_markers[i].end_line == paint_markers[i].line;
                                    let w = if deleted { px(width + 3.0) } else { px(width) };
                                    window.paint_quad(fill(Bounds::new(point(bounds.left(), top), size(w, bottom - top)), paint_markers[i].color));
                                }
                            }).size_full();
                            let action = s("lineMarkerAction");
                            let (k, m, key2, hit_state) = (self.kernel.clone(), module.to_string(), key.to_string(), st.clone());
                            let inputs = self.module_inputs(module);
                            surface
                                .child(div().id(sid(module, &format!("{path}/markers"))).absolute().left_0().top_0().bottom_0().w(px(width + 3.0))
                                    .when(!action.is_empty(), |d| d.cursor_pointer().on_mouse_down(MouseButton::Left, move |ev, window, cx| {
                                        let spans = editor::marker_spans(hit_state.read(cx), &markers);
                                        let hit = spans.iter().find(|(t, b, _)| ev.position.y >= *t - px(2.0) && ev.position.y <= *b + px(2.0));
                                        if let Some((top, _, i)) = hit {
                                            window.prevent_default(); cx.stop_propagation();
                                            let editor_top = hit_state.read(cx).input_bounds().origin.y;
                                            Self::fire(&k, &m, &inputs, &action, &key2, None, json!({"marker": markers[*i].value, "y": f32::from(*top - editor_top)}), cx);
                                        }
                                    }))
                                    .child(strip))
                                .into_any_element()
                        }
                    }
                    None => div().p_3().text_sm().text_color(theme_muted).child(placeholder).into_any_element(),
                };
                if self.editors.len() > 48 {
                    let mut v: Vec<(String, Instant)> = self.editors.iter().map(|(k, (_, t))| (k.clone(), *t)).collect();
                    v.sort_by_key(|x| x.1);
                    for (k, _) in v.into_iter().take(16) {
                        self.editors.remove(&k);
                        self.editor_subs.remove(&k);
                        self.editor_views.remove(&k);
                        self.editor_search.remove(&k);
                        self.editor_bind.remove(&k);
                        self.editor_seq.remove(&k);
                        self.editor_syntax.remove(&k);
                        self.editor_names.remove(&k);
                        self.editor_reveal.remove(&k);
                        self.editor_wrap.remove(&k);
                        self.editor_assist.remove(&k);
                    }
                }
                self.apply_base(div(), n, cx).flex().flex_col().size_full().min_w_0().min_h_0().overflow_hidden().child(body).into_any_element()
            }
            "diff" => {
                let doc_h = n.get("document").and_then(|d| d.as_str()).map(|s| s.to_string());
                let mode = if n["mode"].as_str() == Some("split") { DiffMode::Split } else { DiffMode::Unified };
                let body = match doc_h.and_then(|h| self.kernel.handles.get_kernel::<Document>(&h, "document").map(|d| (h, d))) {
                    // Documents are immutable per handle: parse once, not on every frame.
                    Some((h, _)) if self.diffs.contains_key(&h) => {
                        let entry = self.diffs.get_mut(&h).unwrap();
                        entry.1 = Instant::now();
                        let st = entry.0.clone();
                        self.diff_surface(module, n, &path, st, mode, cx)
                    }
                    Some((h, doc)) => match DiffFile::parse(&doc.text) {
                        Ok(files) if files.is_empty() => div().p_3().text_sm().text_color(theme_muted).child(s("emptyText")).into_any_element(),
                        Ok(files) => {
                            let entry = self.diffs.entry(h).or_insert_with(|| (cx.new(|cx| {
                                let mut state = DiffState::new(files, cx).with_mode(mode);
                                if b("filesCollapsed") {
                                    let paths: Vec<_> = state.files().iter().map(|file| file.path().clone()).collect();
                                    for path in paths { state.set_file_collapsed(path.as_str(), true, cx); }
                                }
                                state
                            }), Instant::now()));
                            entry.1 = Instant::now();
                            let st = entry.0.clone();
                            self.diff_surface(module, n, &path, st, mode, cx)
                        }
                        Err(e) => div().p_3().text_sm().text_color(cx.theme().danger).child(format!("Cannot parse diff: {}", e.message())).into_any_element(),
                    },
                    None => div().p_3().text_sm().text_color(theme_muted).child(s("placeholder")).into_any_element(),
                };
                if self.diffs.len() > 24 {
                    let mut v: Vec<(String, Instant)> = self.diffs.iter().map(|(k, (_, t))| (k.clone(), *t)).collect();
                    v.sort_by_key(|x| x.1);
                    for (k, _) in v.into_iter().take(8) {
                        self.diffs.remove(&k);
                    }
                }
                self.apply_base(div(), n, cx).flex().flex_col().size_full().min_w_0().min_h_0().overflow_hidden().child(body).into_any_element()
            }
            "terminal" => {
                let pty = n.get("pty").and_then(|d| d.as_str()).map(|s| s.to_string());
                let body = match pty.and_then(|h| self.kernel.handles.get_kernel::<PtySession>(&h, "pty").map(|p| (h, p))) {
                    Some((h, sess)) => {
                        let view = self.terminals.entry(h).or_insert_with(|| cx.new(|cx| TerminalView::new(sess, cx))).clone();
                        view.into_any_element()
                    }
                    None => div().p_3().text_sm().text_color(theme_muted).child(s("placeholder")).into_any_element(),
                };
                self.apply_base(div(), n, cx).flex().flex_col().size_full().min_w_0().min_h_0().overflow_hidden().child(body).into_any_element()
            }
            "surface" => {
                let handle = n.get("surface").and_then(|d| d.as_str()).map(str::to_owned);
                let binding = surface_view::Binding::from_node(module, key, n);
                let body = match handle.and_then(|h| self.kernel.handles.get_kernel::<crate::host::surface::Surface>(&h, "surface").map(|s| (h, s))) {
                    Some((h, surface)) => {
                        let kernel = self.kernel.clone();
                        let view = self.surfaces.entry((h, module.to_owned(), path.clone())).or_insert_with(|| cx.new(|cx| surface_view::SurfaceView::new(surface, kernel, binding.clone(), cx))).clone();
                        view.update(cx, |v, cx| if v.binding != binding { v.binding = binding; cx.notify(); });
                        view.into_any_element()
                    }
                    None => div().size_full().flex().items_center().justify_center().text_sm().text_color(theme_muted)
                        .child(n["placeholder"].as_str().unwrap_or("").to_string()).into_any_element(),
                };
                self.apply_base(div(), n, cx).flex().flex_col().size_full().min_w_0().min_h_0().overflow_hidden().child(body).into_any_element()
            }
            "transcript" => {
                // Generic follow-to-bottom list with history paging and scroll anchoring. Items are
                // module nodes (`children`); `followKey` changing re-enters follow mode (e.g. the
                // last user message), `scrollKey` separates scroll state (e.g. per conversation).
                let items = n.get("children").and_then(|m| m.as_array()).map(Vec::as_slice).unwrap_or(&[]);
                let msgs = items;
                let scroll_key = format!("{module}::{path}/{}", n["scrollKey"].as_str().unwrap_or("default"));
                let state = self.scrolls.entry(scroll_key).or_default();
                let first_message = msgs.first().and_then(|message| message["key"].as_str()).map(str::to_owned);
                let last_message = msgs.last().and_then(|message| message["key"].as_str()).map(str::to_owned);
                let changed = state.first_message != first_message || state.last_message != last_message;
                let preserving = b("preserveScrollOnChange") && changed;
                let prepended = state.first_message != first_message && state.first_message.as_ref().is_some_and(|old| msgs.iter().any(|message| message["key"].as_str() == Some(old.as_str())));
                if preserving || prepended {
                    let positions = state.positions.borrow();
                    let anchor = msgs.iter().filter_map(|message| message["key"].as_str())
                        .find_map(|key| positions.get(key).map(|y| (key.to_string(), *y)));
                    if let Some(base) = state.geometry.get() {
                        *state.anchor_key.borrow_mut() = anchor.as_ref().map(|(key, _)| key.clone());
                        state.prepend.set(Some(transcript_scroll::PrependAnchor { base, last_max: base.max, stable_frames: 0, anchor_y: anchor.map(|(_, y)| y - state.viewport_y.get()), applied: None }));
                    }
                    state.following.set(false);
                    state.user_scrolled_up.set(true);
                }
                state.positions.borrow_mut().clear();
                if state.first_message != first_message { state.history_requested.set(false); }
                if state.last_message != last_message { state.bottom_requested.set(false); }
                state.first_message = first_message;
                state.last_message = last_message;
                let last_user = n["followKey"].as_str().map(str::to_owned);
                let reset = n["scrollReset"].as_u64();
                let requested_reset = reset != state.scroll_reset && state.scroll_reset.is_some();
                if requested_reset || (!preserving && !prepended && state.last_user != last_user) {
                    state.following.set(true);
                    state.geometry.set(None);
                    state.prepend.set(None);
                    state.user_scrolled_up.set(false);
                }
                state.scroll_reset = reset;
                state.last_user = last_user;
                let prepend = state.prepend.clone();
                let history_requested = state.history_requested.clone();
                let bottom_requested = state.bottom_requested.clone();
                let user_scrolled_up = state.user_scrolled_up.clone();
                let message_positions = state.positions.clone();
                let anchor_positions = state.positions.clone();
                let anchor_key = state.anchor_key.clone();
                let viewport_y = state.viewport_y.clone();
                let viewport_h = state.viewport_h.clone();
                let wheel_viewport_h = state.viewport_h.clone();
                let bottom_action = s("bottomAction");
                let has_older = b("hasOlder");
                let loading_older = b("loadingOlder");
                let older_action = s("loadOlderAction");
                let scrollbar_mode = match s("scrollbarMode").as_str() {
                    "scrolling" => ScrollbarMode::Scrolling,
                    "hover" => ScrollbarMode::Hover,
                    _ => ScrollbarMode::Always,
                };
                let load_kernel = self.kernel.clone();
                let load_module = module.to_string();
                let load_key = key.to_string();
                let handle = state.handle.clone();
                let following = state.following.clone();
                let geometry = state.geometry.clone();
                if following.get() && geometry.get().is_none() { handle.scroll_to_bottom(); }
                let paint_handle = handle.clone();
                let wheel_following = following.clone();
                let wheel_up = user_scrolled_up.clone();
                let wheel_handle = handle.clone();
                let wheel_requested = history_requested.clone();
                let wheel_kernel = load_kernel.clone();
                let wheel_module = load_module.clone();
                let wheel_action = older_action.clone();
                let wheel_key = load_key.clone();
                let scrollbar_bounds = window.use_keyed_state(
                    (ElementId::from(sid(module, &path)), "scrollbar-bounds"), cx,
                    |_, _| scrollbar_layer::Geometry::default(),
                ).read(cx).clone();
                let measured_scrollbar = scrollbar_bounds.clone();
                let follow_layout = canvas(move |bounds, window, _| {
                    measured_scrollbar.set(Some((bounds, window.content_mask())));
                }, move |bounds, (), window, cx| {
                    viewport_y.set(f32::from(bounds.origin.y));
                    viewport_h.set(f32::from(bounds.size.height));
                    let prefetch = transcript_scroll::prefetch_offset(f32::from(bounds.size.height));
                    let current = transcript_scroll::Geometry { max: f32::from(paint_handle.max_offset().y), offset: f32::from(paint_handle.offset().y) };
                    if let Some(anchor) = prepend.get() {
                        let mut anchor = transcript_scroll::carry_user_scroll(anchor, current.offset);
                        let measured_y = anchor_key.borrow().as_ref().and_then(|key| anchor_positions.borrow().get(key).map(|y| *y - viewport_y.get()));
                        let wanted = match (anchor.anchor_y, measured_y) {
                            (Some(old_y), Some(new_y)) => transcript_scroll::anchored_offset(current, old_y, new_y),
                            _ => transcript_scroll::prepended_offset(anchor.base, current.max),
                        };
                        let settled = (current.max - anchor.last_max).abs() <= 1.0 && (current.offset - wanted).abs() <= 1.0;
                        anchor.stable_frames = if settled { anchor.stable_frames + 1 } else { 0 };
                        anchor.last_max = current.max;
                        if (current.offset - wanted).abs() > 1.0 { paint_handle.set_offset(point(paint_handle.offset().x, px(wanted))); }
                        anchor.applied = Some(wanted);
                        geometry.set(Some(transcript_scroll::Geometry { max: current.max, offset: wanted }));
                        prepend.set(if anchor.stable_frames >= 2 { None } else { Some(anchor) });
                        { redraw_stats::cause("anim:transcript-anchor"); window.request_animation_frame(); }
                        return;
                    }
                    if let Some(old) = geometry.get() {
                        if (current.max - old.max).abs() <= 1.0 && (current.offset - old.offset).abs() > 1.0 {
                            user_scrolled_up.set(current.offset > old.offset);
                        }
                    }
                    following.set(transcript_scroll::following_bottom(following.get(), geometry.get(), current));
                    geometry.set(Some(current));
                    if current.offset < prefetch - 80.0 { history_requested.set(false); }
                    if current.max + current.offset > 80.0 { bottom_requested.set(false); }
                    if following.get() && !user_scrolled_up.get() && !loading_older && !bottom_action.is_empty() && !bottom_requested.replace(true) {
                        Self::fire(&load_kernel, &load_module, &[], &bottom_action, &load_key, None, Value::Null, cx);
                    }
                    if !following.get() && current.offset >= prefetch && has_older && !loading_older && !older_action.is_empty() && !history_requested.replace(true) {
                        Self::fire(&load_kernel, &load_module, &[], &older_action, &load_key, None, Value::Null, cx);
                    }
                    // Rich text and image layout can finish after the first scroll request.
                    // Correct against the measured extent until the last line is actually visible.
                    if following.get() && current.max + current.offset > 1.0 {
                        paint_handle.scroll_to_bottom();
                        { redraw_stats::cause("anim:transcript-follow"); window.request_animation_frame(); }
                    }
                }).absolute().inset_0();
                let gap = n["gap"].as_f64().unwrap_or(6.0).clamp(0.0, 64.0) as f32;
                let pad = n["padding"].as_f64().unwrap_or(8.0).clamp(0.0, 64.0) as f32;
                let mut list = v_flex().w_full().min_w_0().flex_shrink_0().overflow_hidden().gap(px(gap)).p(px(pad));
                // Items are ordinary module nodes; the renderer only measures them for scroll anchoring.
                for item in items.iter() {
                    let item_key = item["key"].as_str().unwrap_or("item").to_string();
                    let el = self.node(module, item, &path, depth, window, cx);
                    list = list.child(Self::measured_message(el, &item_key, message_positions.clone()));
                }
                // The transcript must take only the space its parent gives it and scroll internally;
                // flex_1 + min_h_0 (rather than a percentage height) keeps it bounded when messages grow.
                let viewport = div().id(sid(module, &path)).flex_1().min_w_0().min_h_0().w_full().relative()
                    .overflow_x_hidden().overflow_y_scroll().track_scroll(&handle).child(list);
                let viewport = scroll_chain::chain(viewport, handle.clone(), move |event, _, cx| {
                    let up = event.delta.pixel_delta(px(18.0)).y > px(0.0);
                    wheel_up.set(up);
                    if up {
                        wheel_following.set(false);
                        if f32::from(wheel_handle.offset().y) >= transcript_scroll::prefetch_offset(wheel_viewport_h.get()) && has_older && !loading_older && !wheel_action.is_empty() && !wheel_requested.replace(true) {
                            Self::fire(&wheel_kernel, &wheel_module, &[], &wheel_action, &wheel_key, None, Value::Null, cx);
                        }
                    }
                });
                let scrollbar = match &self.scrollbar_layer {
                    Some(layer) => {
                        layer.borrow_mut().insert(path.clone(), scrollbar_layer::Binding { handle: handle.clone(), mode: scrollbar_mode, geometry: scrollbar_bounds });
                        Empty.into_any_element()
                    }
                    None => Scrollbar::vertical(&handle).mode(scrollbar_mode).viewport_from_layout().into_any_element(),
                };
                self.apply_base(v_flex(), n, cx).relative().min_w_0().min_h_0().overflow_hidden()
                    .child(viewport)
                    .child(follow_layout)
                    .child(scrollbar)
                    .into_any_element()
            }
            "approvalPanel" => {
                let count = self.kernel.approvals.count();
                let el = if count > 0 {
                    div().px_2().text_xs().rounded(px(4.0)).bg(cx.theme().warning.opacity(0.2)).text_color(cx.theme().warning).child(format!("⚠ {count} approval(s) pending"))
                } else {
                    div().text_xs().text_color(theme_muted).child("no pending approvals")
                };
                el.into_any_element()
            }
            "securityPreferences" if module == "settings" => self.security_preferences(cx),
            "slider" => self.render_slider(module, key, n, window, cx),
            "colorPicker" => self.render_color_picker(module, key, n, window, cx),
            "divider" => div().h(px(1.0)).w_full().bg(cx.theme().border).into_any_element(),
            "spacer" => div().flex_1().into_any_element(),
            "modal" => {
                self.modals.push((module.to_string(), path.clone(), n.clone()));
                div().into_any_element()
            }
            other => div().text_xs().text_color(cx.theme().danger).child(format!("unknown node type '{other}'")).into_any_element(),
        }
    }

    fn diff_surface(&self, module: &str, n: &Value, path: &str, st: Entity<DiffState>, mode: DiffMode, cx: &mut Context<Self>) -> AnyElement {
        if st.read(cx).mode() != mode { st.update(cx, |d, cx| d.set_mode(mode, cx)); }
        let diff = Diff::new(&st).soft_wrap(n["softWrap"].as_bool().unwrap_or(false)).line_number(true).syntax_highlight(true).header_visible(n["header"].as_bool().unwrap_or(true)).size_full();
        let mut surface = div().relative().size_full().min_w_0().min_h_0().child(diff);
        if let Some(nav) = n.get("changeNavigation").filter(|v| v.is_object()) {
            let prev = st.clone();
            let next = st.clone();
            surface = surface.child(
                div().absolute().bottom(px(16.0)).right(px(20.0)).flex().gap_1().p_1()
                    .rounded(px(8.0)).bg(cx.theme().background).border_1().border_color(cx.theme().border).shadow_md()
                    .child(Button::new(sid(module, &format!("{path}/previous-change"))).label("⌃").small()
                        .tooltip(nav["previous"].as_str().unwrap_or_default().to_string())
                        .on_click(move |_, _, cx| { prev.update(cx, |d, cx| d.previous_change(cx)); }))
                    .child(Button::new(sid(module, &format!("{path}/next-change"))).label("⌄").small()
                        .tooltip(nav["next"].as_str().unwrap_or_default().to_string())
                        .on_click(move |_, _, cx| { next.update(cx, |d, cx| d.next_change(cx)); }))
            );
        }
        surface.into_any_element()
    }

    fn measured_message(element: AnyElement, key: &str, positions: std::rc::Rc<std::cell::RefCell<HashMap<String, f32>>>) -> Div {
        let key = key.to_string();
        div().relative().w_full().min_w_0().flex_shrink_0().child(element)
            .child(canvas(move |bounds, _, _| { positions.borrow_mut().insert(key, f32::from(bounds.origin.y)); }, |_, _, _, _| {}).absolute().inset_0())
    }

    fn render_modal(&mut self, module: &str, path: &str, n: &Value, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let title = n.get("title").and_then(|t| t.as_str()).unwrap_or("").to_string();
        let close = n.get("closeAction").and_then(|t| t.as_str()).map(|s| s.to_string());
        let kids = self.children(module, n, path, 1, window, cx);
        let k = self.kernel.clone();
        let m = module.to_string();
        let inputs = self.module_inputs(module);
        div().id(sid(module, &format!("{path}/backdrop"))).absolute().top_0().left_0().size_full().occlude().bg(black().opacity(0.35)).flex().items_center().justify_center()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .child(style::apply(v_flex().id(sid(module, &format!("{path}/card"))).occlude().w(px(n["width"].as_f64().unwrap_or(640.0).clamp(200.0, 4096.0) as f32)).max_w(relative(0.95)).max_h(relative(0.85)).overflow_y_scroll().gap_2().p_4().rounded(px(8.0))
                .bg(cx.theme().background).border_1().border_color(cx.theme().border).shadow_lg(), &n["style"], cx)
                .child(h_flex().child(div().flex_1().font_weight(FontWeight::BOLD).child(title))
                    .when_some(close, |d, a| d.child(Button::new(sid(module, &format!("{path}/close"))).label("✕").ghost().small()
                        .on_click(move |_, _, cx| Self::fire(&k, &m, &inputs, &a, "close", None, Value::Null, cx)))))
                .children(kids))
            .into_any_element()
    }

    /// Trusted approval chrome: rendered by the kernel from its own queue. Only a real click here
    /// can resolve an approval.
    fn render_approvals(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let reqs = self.kernel.approvals.snapshot();
        let Some(req) = reqs.first().cloned() else {
            self.approval_secret = None;
            return None;
        };
        let more = reqs.len() - 1;
        let secret = req.secret_label.as_ref().map(|_| self.approval_secret_input(&req.id, window, cx));
        if secret.is_none() {
            self.approval_secret = None;
        }
        let mono = cx.theme().mono_font_family.clone();
        let mut buttons = h_flex().gap_2();
        for o in &req.options {
            let k = self.kernel.clone();
            let id = req.id.clone();
            let oid = o.id.clone();
            let mut btn = Button::new(SharedString::from(format!("approval::{}::{}", req.id, o.id))).label(o.label.clone());
            btn = match o.kind.as_str() { "allow" => btn.primary(), "deny" => btn.danger(), _ => btn };
            let field = secret.clone().filter(|_| o.kind == "allow");
            buttons = buttons.child(btn.on_click(move |_, _, cx| match &field {
                Some(field) => Self::submit_secret(&k, &id, field, cx),
                None => k.approvals.resolve_from_native_ui(&id, &oid),
            }));
        }
        Some(div().absolute().top_0().left_0().size_full().occlude().bg(black().opacity(0.5)).flex().items_center().justify_center()
            .child(v_flex().w(px(760.0)).max_w(relative(0.95)).max_h(relative(0.9)).gap_2().p_4().rounded(px(10.0)).bg(cx.theme().background).border_2().border_color(cx.theme().warning).shadow_lg()
                .child(h_flex().gap_2().child(div().text_xs().px_2().rounded(px(4.0)).bg(cx.theme().warning.opacity(0.25)).child(if secret.is_some() { "KERNEL PROMPT" } else { "KERNEL APPROVAL" }))
                    .child(div().text_xs().text_color(cx.theme().muted_foreground).child(format!("requested by module '{}' (generation {}) · operation {}", req.module, req.generation, req.operation))))
                .child(div().text_lg().font_weight(FontWeight::BOLD).child(req.title.clone()))
                .when(req.module_supplied, |d| d.child(div().text_xs().text_color(cx.theme().warning).child("The text below was supplied by the module/agent, not verified by the kernel.")))
                .child(div().id("approval-detail").flex_1().min_h(px(80.0)).max_h(px(480.0)).overflow_y_scroll().track_scroll(&self.approval_scroll).p_2().rounded(px(4.0)).bg(cx.theme().muted)
                    .child(div().text_xs().font_family(mono).child(req.detail.clone())))
                .when_some(secret, |d, field| d.child(v_flex().gap_1().child(div().text_sm().font_weight(FontWeight::MEDIUM).child(req.secret_label.clone().unwrap_or_default())).child(Input::new(&field).mask_toggle())))
                .child(h_flex().child(div().flex_1().text_xs().text_color(cx.theme().muted_foreground).child(if more > 0 { format!("{more} more pending") } else { String::new() })).child(buttons)))
            .into_any_element())
    }

    fn approval_secret_input(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        if let Some((current, field, _)) = &self.approval_secret {
            if current == id {
                return field.clone();
            }
        }
        let field = cx.new(|cx| InputState::new(window, cx).masked(true));
        let (k, request) = (self.kernel.clone(), id.to_string());
        let sub = cx.subscribe_in(&field, window, move |_: &mut Shell, field, ev: &InputEvent, _, cx| {
            if let InputEvent::PressEnter { .. } = ev {
                Self::submit_secret(&k, &request, field, cx);
            }
        });
        window.focus(&field.read(cx).focus_handle(cx), cx);
        self.approval_secret = Some((id.to_string(), field.clone(), sub));
        field
    }

    /// A real gesture on the prompt's own field; an empty field is not an answer.
    fn submit_secret(k: &Arc<Kernel>, id: &str, field: &Entity<InputState>, cx: &mut App) {
        let text = field.read(cx).value().to_string();
        if !text.is_empty() {
            k.approvals.resolve_secret_from_native_ui(id, crate::approvals::Secret::new(text));
        }
    }

    fn render_safe_mode(&mut self, cx: &mut Context<Self>) -> AnyElement {
        if let Some(status) = self.kernel.setup_status.lock().clone() {
            let kernel = self.kernel.clone();
            return v_flex().size_full().p_4().gap_3()
                .child(div().text_lg().font_weight(FontWeight::BOLD).child("Plugin setup"))
                .child(div().text_sm().child(status))
                .child(Button::new("setup::retry").label("Retry setup").on_click(move |_, _, _| {
                    let kernel = kernel.clone();
                    std::thread::spawn(move || kernel.boot());
                })).into_any_element();
        }
        let mods = self.kernel.modules_json();
        let mut list = v_flex().gap_1();
        for m in mods.as_array().cloned().unwrap_or_default() {
            let id = m["id"].as_str().unwrap_or("").to_string();
            let enabled = self.kernel.plugin_enabled(&id);
            let label = m["active"]["label"].as_str().map(|s| s.to_string()).unwrap_or_else(|| format!("{id} ({})", if enabled { "inactive" } else { "disabled" }));
            let err = m["lastError"].as_str().unwrap_or("").to_string();
            let k = self.kernel.clone();
            let id2 = id.clone();
            let mut row = h_flex().gap_2().child(div().w(px(220.0)).text_sm().font_family(cx.theme().mono_font_family.clone()).child(label))
                .child(div().flex_1().text_xs().text_color(if err.is_empty() || !enabled { cx.theme().muted_foreground } else { cx.theme().danger }).child(if err.is_empty() { "ok".to_string() } else { err }));
            if enabled {
                row = row.child(Button::new(SharedString::from(format!("safe::rb::{id}"))).label("Roll back").small().on_click(move |_, _, _| {
                    let k = k.clone();
                    let id = id2.clone();
                    std::thread::spawn(move || {
                        let r = k.rollback(None, &id, None, false, false);
                        k.ui.send(UiMsg::Toast { level: if r.is_ok() { "info" } else { "error" }.into(), text: format!("rollback {id}: {}", r.map(|_| "ok".to_string()).unwrap_or_else(|e| e.to_string())) });
                    });
                }));
            } else if self.kernel.grants.escalation(&self.kernel.manifests.lock().get(&id).map(|(m, _)| m.clone()).unwrap_or_default()).is_empty() {
                // Kernel chrome may re-enable a plugin that needs no new permissions (e.g. a
                // disabled built-in root); widening trust still requires the in-app approval path.
                row = row.child(Button::new(SharedString::from(format!("safe::en::{id}"))).label("Enable").small().on_click(move |_, _, _| {
                    let k = k.clone();
                    let id = id2.clone();
                    std::thread::spawn(move || {
                        let r = k.enable_plugin(None, &id);
                        k.ui.send(UiMsg::Toast { level: if r.is_ok() { "info" } else { "error" }.into(), text: format!("enable {id}: {}", r.map(|_| "ok".to_string()).unwrap_or_else(|e| e.to_string())) });
                        k.rerender_all_ui();
                    });
                }));
            }
            list = list.child(row);
        }
        let k = self.kernel.clone();
        v_flex().size_full().p_4().gap_3()
            .child(div().text_lg().font_weight(FontWeight::BOLD).child("Hato — safe mode"))
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child("No enabled plugin providing the window root (shell.root) is available. The kernel keeps running; terminals and agent processes are preserved. Roll back or enable plugins below (native action, no approval prompt needed because this is kernel chrome)."))
            .child(Button::new("safe::rerender").label("Retry rendering").on_click(move |_, _, _| k.rerender_all_ui()))
            .child(div().id("safe-list").flex_1().overflow_y_scroll().child(list))
            .into_any_element()
    }
}


impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        redraw_stats::frame();
        self.modals.clear();
        self.motion.begin();
        self.begin_frame();
        self.rendered_editor_hovers.clear();
        let root = self.kernel.root_module();
        let layout_ok = root.as_ref().map(|r| self.trees.contains_key(r) || self.kernel.router.active(r).is_some()).unwrap_or(false);
        let chrome_tree = match self.only_module.as_deref() {
            Some("__snapshot") => self.trees.get("__snapshot"),
            Some(_) => None,
            None if layout_ok && !self.show_safe_mode => root.as_ref().and_then(|id| self.trees.get(id)),
            None => None,
        };
        self.window_chrome.update(chrome_tree, window, cx);
        let body = if let Some(m) = self.only_module.clone() {
            self.render_slot(&m, "__root", 0, window, cx)
        } else if let (true, false, Some(root)) = (layout_ok, self.show_safe_mode, root) {
            self.render_slot(&root, "__root", 0, window, cx)
        } else {
            v_flex().size_full().child(TitleBar::new().child("Hato")).child(self.render_safe_mode(cx)).into_any_element()
        };
        // Drop native state for terminals whose PTY handle disappeared.
        let live: HashSet<String> = self.kernel.handles.handles_of_kind("pty").into_iter().collect();
        self.terminals.retain(|h, _| live.contains(h));
        let live_surfaces: HashSet<String> = self.kernel.handles.handles_of_kind("surface").into_iter().collect();
        self.surfaces.retain(|(h, _, _), _| live_surfaces.contains(h));
        let floats = std::mem::take(&mut self.lay.floats);
        let float_els: Vec<AnyElement> = floats.iter().map(|(m, p, n)| self.render_float(m, p, n, window, cx)).collect();
        let drag_layer = self.drag_overlay(cx);
        self.sync_windows(window, cx);
        let modals = std::mem::take(&mut self.modals);
        let modal_els: Vec<AnyElement> = modals.iter().map(|(m, p, n)| self.render_modal(m, p, n, window, cx)).collect();
        self.prune_editor_hovers();
        let approvals = self.render_approvals(window, cx);
        let security_indicator = self.auto_approve_indicator(window, cx);
        let security_confirmation = self.security_confirmation(cx);
        let toasts = self.render_toasts(window, cx);
        let popovers = self.render_popovers(window, cx);
        self.prune_presence(window);
        let _ = &self.submit_queue;
        // Hover-revealed window buttons: watch the pointer window-wide (no hitbox can occlude it).
        let pointer_watch = self.window_chrome.tracks_pointer(window).then(|| {
            let this = cx.entity().downgrade();
            canvas(|_, _, _| {}, move |_, _, window, _| {
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture { return; }
                    let _ = this.update(cx, |this, cx| {
                        if this.window_chrome.pointer_moved(event.position, window, cx) { cx.notify(); }
                    });
                });
            }).absolute().size_0()
        });
        div().size_full().relative().flex().flex_col().overflow_hidden().bg(cx.theme().background).text_color(cx.theme().foreground).font_family(cx.theme().font_family.clone()).font_weight(theme::font_weight(cx))
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" && this.dismiss_open_editor_hover(cx) {
                    window.prevent_default();
                    cx.stop_propagation();
                }
            }))
            .children(self.window_chrome.caption_fallback(window))
            .child(div().flex_1().min_h_0().min_w_0().overflow_hidden().flex().flex_col().child(body))
            .children(float_els)
            .children(modal_els)
            .children(popovers)
            .child(toasts)
            .children(security_indicator)
            .children(approvals)
            .children(security_confirmation)
            .children(drag_layer)
            .children(self.window_chrome.drawn_buttons(window, cx))
            .children(pointer_watch)
    }
}

pub fn run(cfg: Config) {
    let (bridge, rx) = UiBridge::new();
    let kernel = match Kernel::new_gui(cfg, bridge) {
        Ok(k) => k,
        Err(e) => {
            eprintln!("hato: kernel init failed: {e:#}");
            std::process::exit(1);
        }
    };
    let t0 = Instant::now();
    // Built-in component icons (the Windows/Linux title bar's minimize/maximize/close glyphs,
    // checkmarks, chevrons…) load from this bundle; without it they render empty.
    let app = gpui_kit::application().with_assets(gpui_kit::assets::Assets);
    let k2 = kernel.clone();
    app.run(move |cx| {
        gpui_kit::init(cx);
        terminal_view::init(cx);
        surface_view::init(cx);
        // macOS has its own fullscreen control and shortcut. Intercept so a focused terminal or editor
        // cannot swallow the only way in and out.
        #[cfg(not(target_os = "macos"))]
        cx.intercept_keystrokes(|event, window, cx| {
            if event.keystroke.key == "f11" && !event.keystroke.modifiers.modified() {
                window.toggle_fullscreen();
                cx.stop_propagation();
            }
        })
        .detach();
        theme::init(cx, &k2.cfg.data_dir);
        cx.on_app_quit({
            let k = k2.clone();
            move |_| {
                k.shutdown();
                async {}
            }
        })
        .detach();
        let bounds = Bounds::centered(None, size(px(1480.0), px(920.0)), cx);
        let rx = std::cell::RefCell::new(Some(rx));
        let k3 = k2.clone();
        let opened = gpui_kit::open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..TitleBar::window_options() },
            cx,
            move |window, cx| {
                let rx = rx.borrow_mut().take().unwrap();
                cx.new(|cx| Shell::new(k3.clone(), rx, window, cx))
            },
        );
        let main_id = match &opened {
            Ok((h, _)) => Some(h.window_id()),
            Err(_) => None,
        };
        if let Err(e) = opened {
            eprintln!("hato: cannot open window: {e:#}");
            std::process::exit(1);
        }
        // Quit when the main window closes (detached panel windows close independently).
        cx.on_window_closed(move |cx, _| {
            let main_open = main_id.map(|id| cx.windows().iter().any(|w| w.window_id() == id)).unwrap_or(false);
            if !main_open || cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        // Boot modules off the UI thread; trees arrive asynchronously.
        let k4 = k2.clone();
        std::thread::spawn(move || {
            k4.boot();
            if k4.cfg.dev_watch {
                log::warn!("--dev-watch enabled: changed build/modules/*.mjs seeds are activated WITHOUT approval prompts");
                k4.start_dev_watch();
            }
            log::info!("boot completed in {} ms: {}", t0.elapsed().as_millis(), serde_json::to_string(&*k4.boot_report.lock()).unwrap_or_default());
        });
        cx.activate(true);
    });
}

/// `visibleWhen: "windowed" | "fullscreen"`; absent or unknown values are always visible.
pub(crate) fn visible_in(node: &Value, fullscreen: impl FnOnce() -> bool) -> bool {
    match node["visibleWhen"].as_str() {
        Some("windowed") => !fullscreen(),
        Some("fullscreen") => fullscreen(),
        _ => true,
    }
}

#[cfg(test)]
mod visible_when_tests {
    use super::visible_in;
    use serde_json::json;

    #[test]
    fn visible_when_follows_window_state() {
        let windowed = json!({"type": "row", "visibleWhen": "windowed"});
        let full = json!({"type": "row", "visibleWhen": "fullscreen"});
        let plain = json!({"type": "row"});
        assert!(visible_in(&windowed, || false) && !visible_in(&windowed, || true));
        assert!(!visible_in(&full, || false) && visible_in(&full, || true));
        assert!(visible_in(&plain, || false) && visible_in(&plain, || true));
        assert!(visible_in(&plain, || panic!("unconditional nodes must not query the platform")));
        assert!(visible_in(&json!({"visibleWhen": "sometimes"}), || panic!("unknown visibility must not query the platform")));
    }
}
