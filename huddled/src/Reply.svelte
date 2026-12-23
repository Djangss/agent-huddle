<script lang="ts">
  import { invoke, listen, web } from "./transport";
  import Icon from "./Icon.svelte";
  import type { Session } from "./types";
  import { ui, setDraft, history, pushHistory } from "./ui.svelte";
  import { tick, untrack } from "svelte";
  let { s, fail, focus = false, hint = "Reply…", multi = false }: { s: Session; fail: (e: unknown) => void; focus?: boolean; hint?: string; multi?: boolean } = $props();
  // The draft lives in `ui` and huddled: switching sessions unmounts this field, a reload clears the page.
  let typed = $derived(ui.drafts[`${s.id}:reply`] ?? "");
  $effect(() => setDraft(s.id, "reply", typed));
  let back = $state(-1); // ↑ / ↓ position in this session's sent messages; -1 = not browsing
  let focused = $state(false);
  // Its mascot leans in while you write; leaving the field, emptying it or closing it lets go.
  const writing = $derived(focused && !!typed);
  $effect(() => {
    const id = s.id;
    if (!writing) return;
    ui.typing = id;
    return () => { if (ui.typing === id) ui.typing = null; };
  });
  $effect(() => {
    const id = s.id;
    if (!typed.trim()) return;
    ui.draft = id;
    return () => { if (ui.draft === id) ui.draft = null; };
  });
  // Slash suggestions (#184): a "/" with no space yet lists the session's skills and safe commands; picking types the full name.
  // route (#185): send types it; args needs one of choices after it; terminal opens a menu, so picking it shows an error banner pointing to the terminal.
  type Cmd = { name: string; description: string; route: "send" | "args" | "terminal"; choices?: string[] };
  let cmds = $state<Cmd[] | null>(null);
  $effect(() => {
    void s.id;
    void s.agent;
    void s.model;
    cmds = null;
  });
  let active = $state(0);
  let closed = $state(false);
  const slash = $derived(/^\/\S*$/.test(typed));
  // "/model op": the second level, the choices of an args command.
  const sub = $derived.by(() => {
    const m = /^(\/\S+) (\S*)$/.exec(typed);
    return m && cmds?.find((c) => c.name === m[1] && c.choices) ? m : null;
  });
  $effect(() => {
    if ((!slash && !sub) || cmds) return;
    let live = true;
    invoke<Cmd[]>("slash_commands", { id: s.id }).catch(() => []).then((c) => { if (live) cmds = c; });
    return () => { live = false; };
  });
  $effect(() => {
    void typed;
    active = 0;
    closed = false;
  });
  const matches = $derived.by((): Cmd[] => {
    if (sub && cmds) {
      const parent = cmds.find((c) => c.name === sub[1])!;
      return parent.choices!.filter((ch) => ch.startsWith(sub[2])).map((ch) => ({ name: `${parent.name} ${ch}`, description: "", route: "send" }));
    }
    if (!slash || !cmds) return [];
    const q = typed.toLowerCase();
    return [...cmds.filter((c) => c.name.toLowerCase().startsWith(q)), ...cmds.filter((c) => !c.name.toLowerCase().startsWith(q) && c.name.toLowerCase().includes(q.slice(1)))];
  });
  // A full name already typed: Enter sends it instead of picking again.
  const open = $derived(!closed && matches.length > 0 && !(matches.length === 1 && matches[0].name === typed && matches[0].route === "send"));
  const choose = (c: Cmd) => {
    if (c.route === "terminal") return fail(`${c.name} opens a menu: use it in the session's terminal`);
    typed = c.route === "send" && sub ? c.name : `${c.name} `;
    field?.focus();
  };
  const menu = (e: KeyboardEvent) => {
    if (!open) return false;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") active = (active + (e.key === "ArrowDown" ? 1 : matches.length - 1)) % matches.length;
    else if (e.key === "Enter" || e.key === "Tab") choose(matches[active]);
    else if (e.key === "Escape") closed = true;
    else return false;
    e.preventDefault();
    return true;
  };
  const recall = (e: KeyboardEvent) => {
    if (micKeys(e) || menu(e)) return true;
    const up = e.key === "ArrowUp" && (!typed || back >= 0), down = e.key === "ArrowDown" && back >= 0, h = history(s.id);
    if (!(up || down) || (up && !h.length)) return false;
    e.preventDefault();
    back = Math.max(-1, Math.min(h.length - 1, back + (up ? 1 : -1)));
    typed = h[back] ?? "";
    return true;
  };
  // multi: grows to 8 lines, Enter sends, Shift+Enter starts a line.
  const keys = (e: KeyboardEvent) => {
    if (micKeys(e) || menu(e)) return;
    if (e.key === "Enter" && !e.shiftKey && !e.isComposing) e.preventDefault(), typed.trim() && send();
    else recall(e);
  };
  const grow = (el: HTMLTextAreaElement) => {
    void shown;
    el.style.height = "auto";
    el.style.height = `${el.scrollHeight}px`;
    if (mic) el.scrollTop = el.scrollHeight;
  };
  const send = () => {
    const text = typed;
    typed = "";
    back = -1; // cleared before the call so Enter + Send cannot send it twice
    invoke<boolean>("say", { id: s.id, text }) // true: queued until the turn ends
      .then((queued) => (pushHistory(s.id, text), (ui.sent = { id: s.id, queued })))
      .catch((e) => ((typed = text), fail(e)));
  };
  // Attachments go in as paths: Claude Code reads the file itself. Quoted when they hold a space (tested in a live pane).
  let field = $state<HTMLInputElement | HTMLTextAreaElement>();
  const insert = (paths: string[]) => {
    ui.fed = { id: s.id, seq: ui.fed.seq + 1 };
    const at = field?.selectionStart ?? typed.length, end = field?.selectionEnd ?? at;
    const add = paths.map((p) => (/[\s'"]/.test(p) ? `'${p.replaceAll("'", "'\\''")}'` : p)).join(" ");
    const pre = typed.slice(0, at), post = typed.slice(end);
    typed = `${pre}${pre && !pre.endsWith(" ") ? " " : ""}${add}${post.startsWith(" ") ? "" : " "}${post}`;
  };
  // Ctrl+V: files copied in the file manager (file:// URIs) become their paths; an image is saved by the app first.
  const paste = (e: ClipboardEvent) => {
    const d = e.clipboardData;
    if (!d) return;
    const lines = (d.getData("text/uri-list") || d.getData("text/plain")).split(/\r?\n/).filter((l) => l && !l.startsWith("#"));
    const imgs = [...d.files].filter((f) => f.type.startsWith("image/"));
    if (lines.length && lines.every((l) => l.startsWith("file://"))) return e.preventDefault(), insert(lines.map((u) => decodeURIComponent(new URL(u).pathname)));
    if (!imgs.length) return; // plain text: the normal paste
    e.preventDefault();
    upload(imgs);
  };
  const OK = ["image/png", "image/jpeg", "image/gif", "image/webp"], MAX = 10 << 20; // what save_paste accepts
  // A phone photo can be HEIC or over the cap: redrawn as a JPEG at most 2560 px wide, which Claude reads as well.
  const fit = async (f: File): Promise<Blob> => {
    if (OK.includes(f.type) && f.size <= MAX) return f;
    const b = await createImageBitmap(f);
    const k = Math.min(1, 2560 / Math.max(b.width, b.height));
    const c = Object.assign(document.createElement("canvas"), { width: Math.round(b.width * k), height: Math.round(b.height * k) });
    c.getContext("2d")!.drawImage(b, 0, 0, c.width, c.height);
    return new Promise((ok, no) => c.toBlob((x) => (x ? ok(x) : no("can't read this image")), "image/jpeg", 0.85));
  };
  const send1 = async (f: File) => {
    // Web only: any other file keeps its name on the PC (save_upload); images go the paste way, fitted.
    if (web && !f.type.startsWith("image/")) return invoke<string>("save_upload", new Uint8Array(await f.arrayBuffer()), { headers: { "x-name": encodeURIComponent(f.name) } });
    const b = await fit(f);
    return invoke<string>("save_paste", new Uint8Array(await b.arrayBuffer()), { headers: { "x-mime": b.type } });
  };
  const upload = (files: File[]) => Promise.all(files.map(send1)).then(insert, fail);
  // Web: the picker (camera, photos or files); the files go to the PC and their paths into the reply.
  const pick = (e: Event) => {
    const i = e.currentTarget as HTMLInputElement;
    const files = [...(i.files ?? [])];
    i.value = ""; // picking the same photo again still fires
    if (files.length) upload(files);
  };
  // Dictation (demo): what you say shows at the cursor, dim while you talk. It joins the draft when you stop, to read and fix before Send.
  type Mic = { id: string; seq: number; pre: string; post: string; text: string; ending: boolean };
  let mic = $state<Mic | null>(null);
  const spliced = (m: Mic) => {
    const pre = m.text && m.pre && !/\s$/.test(m.pre) ? `${m.pre} ` : m.pre;
    return [pre + m.text, (m.text && m.post && !/^\s/.test(m.post) ? " " : "") + m.post];
  };
  const shown = $derived(mic ? spliced(mic).join("") : typed);
  const listening = $derived(!!mic);
  $effect(() => {
    if (!listening) return;
    const un = listen<{ seq: number; text?: string; over?: boolean }>("dictation", ({ payload: p }) => {
      if (!mic || p.seq !== mic.seq) return;
      if (p.text) mic.text = p.text;
      else if (p.over) finish(); // it stopped by itself: a minute without a word, ten in all, or no connection
    });
    return () => void un.then((f) => f());
  });
  // Leaving the agent closes the microphone, dictating to another one takes it over: what was heard stays in this one's draft.
  $effect(() => {
    if (!mic || mic.ending || ui.mic === mic.id) return;
    setDraft(mic.id, "reply", spliced(mic).join(""));
    mic = null;
  });
  $effect(() => () => {
    const m = untrack(() => mic);
    if (!m || m.ending) return;
    if (ui.mic === m.id) ui.mic = null;
    setDraft(m.id, "reply", spliced(m).join(""));
    invoke("dictation_stop", { seq: m.seq, keep: false }).catch(() => {});
  });
  let closing: Promise<void> | null = null; // Enter right after a click on the microphone waits for the same last words
  const finish = (keep = true) => (closing ??= close(keep).finally(() => (closing = null)));
  const close = async (keep: boolean) => {
    const m = mic;
    if (!m) return;
    m.ending = true;
    // Claude's session is gone, or another agent took the microphone: the words already on screen are kept.
    const got = await invoke<string>("dictation_stop", { seq: m.seq, keep }).catch((e) => (fail(e), null));
    mic = null;
    if (ui.mic === m.id) ui.mic = null;
    if (!keep) return;
    const text = got || m.text;
    if (!text) return got === null ? undefined : fail("Nothing heard: is the right microphone on?");
    const [before, after] = spliced({ ...m, text });
    setDraft(m.id, "reply", before + after); // not `typed`: this field may be gone by now
    await tick();
    field?.setSelectionRange(before.length, before.length);
  };
  const dictate = async () => {
    if (mic) return finish();
    const at = field?.selectionStart ?? typed.length, end = field?.selectionEnd ?? at;
    mic = { id: s.id, seq: 0, pre: typed.slice(0, at), post: typed.slice(end), text: "", ending: false };
    ui.mic = s.id;
    field?.focus();
    try {
      const seq = await invoke<number>("dictation_start", { id: s.id });
      if (mic) mic.seq = seq;
    } catch (e) {
      mic = ui.mic = null;
      fail(e);
    }
  };
  // While it listens: Enter stops and sends, Esc throws the recording away. The field takes no typing meanwhile.
  const micKeys = (e: KeyboardEvent) => {
    if (!mic || (e.key !== "Enter" && e.key !== "Escape")) return false;
    e.preventDefault();
    e.stopPropagation();
    if (e.key === "Enter") submit();
    else finish(false);
    return true;
  };
  const submit = async () => {
    const id = s.id;
    if (mic) await finish();
    if (s.id === id && typed.trim()) send(); // another agent by now: the text waits in the first one's draft
  };
  // Files dropped on this session's card (App routes the drop here).
  $effect(() => {
    const d = ui.drop;
    if (d?.id === s.id) (ui.drop = null), untrack(() => insert(d.paths));
  });
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions, a11y_no_noninteractive_element_interactions -->
<form class="reply" class:multi onclick={(e) => e.stopPropagation()} onsubmit={(e) => (e.preventDefault(), submit())}>
  {#if multi}<textarea bind:this={field} bind:value={() => shown, (v) => (typed = v)} readonly={listening} class:listening rows="1" onpaste={paste} onfocus={() => (focused = true)} onblur={() => ((focused = false), ui.reply === s.id && (ui.reply = null))} placeholder={listening ? "Listening…" : hint} aria-label={hint} title="Enter sends, Shift+Enter starts a new line" onkeydown={keys} {@attach (el) => { if (focus) el.focus(); }} {@attach grow}></textarea>
  {:else}<input class="field" class:listening bind:this={field} bind:value={() => shown, (v) => (typed = v)} readonly={listening} onpaste={paste} onfocus={() => (focused = true)} onblur={() => (focused = false)} placeholder={listening ? "Listening…" : hint} title={hint} onkeydown={recall} {@attach (el) => { if (focus) el.focus(); }} {@attach (el) => { void shown; if (listening) el.scrollLeft = el.scrollWidth; }} />{/if}
  {#if web}<label class="attach" title="Attach photos or files" aria-label="Attach photos or files"><Icon name="paper-clip" size={18} /><input type="file" multiple onchange={pick} /></label>{/if}
  {#if ui.speech}<button type="button" class="ghost mic" class:on={listening} disabled={mic?.ending} aria-pressed={listening} title={listening ? "Stop (Esc discards)" : "Dictate"} aria-label={listening ? "Stop dictating" : "Dictate"} onmousedown={(e) => e.preventDefault()} onclick={dictate}><Icon name="microphone" size={16} /></button>{/if}
  <button class="btn primary" disabled={!shown.trim()}>Send</button>
  {#if open}
    <ul class="slash popup" role="listbox" aria-label="Commands" onmousedown={(e) => e.preventDefault()}>
      {#each matches as c, i (c.name)}
        <li role="option" aria-selected={i === active} class:on={i === active} title={c.route === "terminal" ? "Opens a menu: use it in the session's terminal" : undefined} {@attach (el) => { if (i === active) el.scrollIntoView({ block: "nearest" }); }} onmousedown={(e) => (e.preventDefault(), choose(c))}><b>{c.name}</b><span>{c.description}</span>{#if c.route === "terminal"}<i>terminal</i>{:else if c.route === "args"}<i>pick</i>{/if}</li>
      {/each}
    </ul>
  {/if}
</form>

<style>
  .slash { position: absolute; left: 0; right: 0; bottom: 100%; margin: 0 0 4px; padding: 4px; list-style: none; z-index: 5; max-height: min(60vh, 260px); overflow-y: auto; overscroll-behavior: contain; scrollbar-width: thin; }
  .slash li { display: flex; gap: 8px; align-items: baseline; padding: 6px 8px; border-radius: 6px; font-size: 12px; cursor: pointer; min-height: 20px; }
  .slash li.on { background: var(--btn); }
  .slash b { color: var(--lime-text); font-weight: 600; white-space: nowrap; }
  .slash span { flex: 1; color: var(--soft); min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .slash i { font-style: normal; font-size: 10px; color: var(--soft); background: var(--btn); border-radius: 4px; padding: 1px 5px; white-space: nowrap; }
  .reply { position: relative; display: flex; gap: 6px; margin-top: 8px; }
  input { flex: 1; min-width: 0; }
  .attach { display: grid; place-items: center; min-width: 44px; color: var(--text); cursor: pointer; }
  .attach input { display: none; }
  .multi { margin: 0; align-items: flex-end; background: var(--well); border: 1px solid var(--line); border-radius: 12px; padding: 6px; }
  .multi:focus-within { border-color: var(--lime-text); }
  textarea { flex: 1; min-width: 0; box-sizing: border-box; max-height: calc(8lh + 10px); resize: none; background: none; color: var(--text); border: 0; outline: 0; padding: 5px 8px; font: inherit; line-height: 1.45; scrollbar-width: thin; }
  .multi .attach { min-width: 32px; align-self: center; }
  .listening { color: var(--muted); } /* not final yet */
  .mic.on { position: relative; border-radius: 999px; background: color-mix(in srgb, var(--lime) 18%, transparent); }
  .mic.on::after { content: ""; position: absolute; inset: 0; border-radius: inherit; background: color-mix(in srgb, var(--lime) 30%, transparent); animation: hear 1.6s ease-out infinite; pointer-events: none; }
  @keyframes hear { from { transform: scale(1); opacity: 1; } to { transform: scale(1.5); opacity: 0; } }
  @media (prefers-reduced-motion: reduce) { .mic.on::after { animation: none; } }
</style>
