<script lang="ts">
  import { invoke, web } from "./transport";
  import Icon from "./Icon.svelte";
  import type { Session } from "./types";
  import { spliced } from "./mic";
  import { keyName, ui, setDraft, history, pushHistory, startMic, stopMic, ticked } from "./ui.svelte";
  import { action, pressed } from "./keys";
  import { isCommand, tickKey, verdict, withTicks } from "./ticks";
  import { isPic, joined, split } from "./pics";
  import Pics from "./Pics.svelte";
  import { tick, untrack } from "svelte";
  let { s, fail, focus = false, hint = "Reply…", multi = false }: { s: Session; fail: (e: unknown) => void; focus?: boolean; hint?: string; multi?: boolean } = $props();
  // The draft lives in `ui` and huddled: switching sessions unmounts this field, a reload clears the page.
  const draft = $derived(ui.drafts[`${s.id}:reply`] ?? "");
  let typed = $derived(split(draft).text);
  let pics = $derived(split(draft).pics); // pasted images: thumbnails here, paths at the end of the draft
  const load = (text: string) => ({ text: typed, pics } = split(text));
  $effect(() => setDraft(s.id, "reply", joined(typed, pics)));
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
    if (!listening && !typed.trim() && !pics.length) return;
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
    const up = e.key === "ArrowUp" && ((!typed && !pics.length) || back >= 0), down = e.key === "ArrowDown" && back >= 0, h = history(s.id);
    if (!(up || down) || (up && !h.length)) return false;
    e.preventDefault();
    back = Math.max(-1, Math.min(h.length - 1, back + (up ? 1 : -1)));
    load(h[back] ?? "");
    return true;
  };
  // multi: grows to 8 lines, Enter sends, Shift+Enter starts a line.
  const keys = (e: KeyboardEvent) => {
    if (micKeys(e) || menu(e)) return;
    if (e.key === "Enter" && !e.shiftKey && !e.isComposing) e.preventDefault(), send();
    else recall(e);
  };
  const grow = (el: HTMLTextAreaElement) => {
    void shown;
    el.style.height = "auto";
    el.style.height = `${el.scrollHeight}px`;
    if (mic) el.scrollTop = el.scrollHeight;
  };
  const send = () => {
    const text = joined(typed.trim() ? typed : "", pics), key = tickKey(s), line = ticks ? verdict(s.todo, ticks) : "";
    if (!text.trim() && !line) return;
    if (line) ui.attached[key] = false;
    load("");
    back = -1; // cleared before the call so Enter + Send cannot send it twice
    invoke<boolean>("say", { id: s.id, text: withTicks(line, text) }) // true: queued until the turn ends
      .then((queued) => (text.trim() && pushHistory(s.id, text), (ui.sent = { id: s.id, queued })))
      .catch((e) => (load(text), line && (ui.attached[key] = true), fail(e)));
  };
  // Attachments go in as paths: Claude Code reads the file itself. Quoted when they hold a space (tested in a live pane).
  let field = $state<HTMLInputElement | HTMLTextAreaElement>();
  const behind = (l: string[]) => l.map((p) => ` ${p}`).join("");
  const insert = (paths: string[]) => {
    ui.fed = { id: s.id, seq: ui.fed.seq + 1 };
    const images = paths.filter(isPic);
    if (images.length) {
      pics = [...pics, ...images];
      if (mic) mic.post += behind(images); // the recording writes the draft when it stops
      paths = paths.filter((p) => !isPic(p));
      if (!paths.length) return;
    }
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
  // Dictation: what you say shows at the cursor, dim while you talk. It joins the draft when you stop, to read and fix before Send.
  const mic = $derived(ui.mic?.id === s.id ? ui.mic : null);
  const listening = $derived(!!mic);
  const shown = $derived(mic ? split(spliced(mic).join("")).text : typed);
  // The ticks Send takes along; a command goes alone and keeps them for the next message.
  const ticks = $derived(isCommand(shown) ? null : ticked(s));
  const me = Symbol(); // the field that opened the microphone closes it when it goes away
  $effect(() => () => { if (ui.mic?.by === me) stopMic(fail); });
  const finish = async (keep = true) => {
    const at = await stopMic(fail, keep);
    await tick();
    if (at !== null) field?.setSelectionRange(at, at);
    return at !== null;
  };
  export const dictate = async () => {
    if (mic) return finish();
    const at = field?.selectionStart ?? typed.length, end = field?.selectionEnd ?? at;
    if (!web || matchMedia("(hover: hover)").matches) field?.focus(); // on a touch screen the keyboard would open over the words
    await startMic(s.id, typed.slice(0, at), typed.slice(end) + behind(pics), me, fail);
  };
  // The dictation key (App): the field that listens stops, else the one it names starts.
  $effect(() => {
    const t = ui.talk;
    if (t && (ui.mic ? ui.mic.by === me : t.id === s.id && t.open === !!multi)) (ui.talk = null), untrack(dictate);
  });
  // While it listens: Enter stops and sends, Esc throws the recording away, the dictation key stops. The field takes no typing meanwhile.
  const micKeys = (e: KeyboardEvent) => {
    const stop = action(ui.keys, pressed(e)) === "m" && !e.repeat; // held down, it would stop what it just started
    if (!mic || (e.key !== "Enter" && e.key !== "Escape" && !stop)) return false;
    e.preventDefault();
    e.stopPropagation();
    if (e.key === "Enter") submit();
    else finish(stop);
    return true;
  };
  const submit = async () => {
    const id = s.id;
    if (mic && !(await finish())) return; // what went wrong is on screen: the words wait in the field
    if (s.id === id) send(); // another agent by now: the text waits in the first one's draft
  };
  // Files dropped on this session's card (App routes the drop here).
  $effect(() => {
    const d = ui.drop;
    if (d?.id === s.id) (ui.drop = null), untrack(() => insert(d.paths));
  });
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions, a11y_no_noninteractive_element_interactions -->
<form class="reply" class:multi class:stacked={!!ticks || pics.length > 0} onclick={(e) => e.stopPropagation()} onsubmit={(e) => (e.preventDefault(), submit())}>
  {#if ticks}<span class="ticks">✓ {s.todo.filter((_, i) => ticks[i]).length} of {s.todo.length} verified<button type="button" class="ghost" title="Send without the checklist" aria-label="Detach the checklist" onmousedown={(e) => e.preventDefault()} onclick={() => (ui.attached[tickKey(s)] = false)}>✕</button></span>{/if}
  {#if pics.length}<Pics {pics} remove={mic ? undefined : (p) => (pics = pics.filter((x) => x !== p))} />{/if}
  {#if multi}<textarea bind:this={field} bind:value={() => shown, (v) => (typed = v)} readonly={listening} class:listening rows="1" onpaste={paste} onfocus={() => (focused = true)} onblur={() => ((focused = false), ui.reply === s.id && (ui.reply = null))} placeholder={mic ? (mic.seq ? "Listening…" : "Starting…") : hint} aria-label={hint} title="Enter sends, Shift+Enter starts a new line" onkeydown={keys} {@attach (el) => { if (focus) el.focus(); }} {@attach grow}></textarea>
  {:else}<input class="field" class:listening bind:this={field} bind:value={() => shown, (v) => (typed = v)} readonly={listening} onpaste={paste} onfocus={() => (focused = true)} onblur={() => (focused = false)} placeholder={mic ? (mic.seq ? "Listening…" : "Starting…") : hint} title={hint} onkeydown={recall} {@attach (el) => { if (focus) el.focus(); }} {@attach (el) => { void shown; if (listening) el.scrollLeft = el.scrollWidth; }} />{/if}
  {#if web}<label class="attach" title="Attach photos or files" aria-label="Attach photos or files"><Icon name="paper-clip" size={18} /><input type="file" multiple onchange={pick} /></label>{/if}
  {#if ui.speech}<button type="button" class="ghost mic" class:on={listening} disabled={mic?.ending} aria-pressed={listening} title={listening ? `Stop (${keyName("m")}), Esc discards` : `Dictate (${keyName("m")})`} aria-label={listening ? "Stop dictating" : "Dictate"} onmousedown={(e) => e.preventDefault()} onclick={dictate}><Icon name="microphone" size={16} /></button>{/if}
  <button class="btn primary" disabled={!shown.trim() && !pics.length && !ticks}>Send</button>
  {#if web && mic}
    <!-- A touch screen has no Esc, and shows no tooltip. -->
    <div class="hears popup"><span role="status">{mic.ending ? "Writing the last words" : mic.seq ? "Listening" : "Starting: wait to speak"}. Your voice goes to Anthropic.</span><button type="button" class="btn" disabled={mic.ending} onclick={() => finish(false)}>Discard</button></div>
  {/if}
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
  .stacked { flex-wrap: wrap; }
  .ticks { flex: 1 0 100%; display: flex; align-items: center; gap: 4px; font-size: 12px; color: var(--lime-text); }
  @media (pointer: coarse) { .ticks button { min-width: 44px; min-height: 32px; } }
  .attach { display: grid; place-items: center; min-width: 44px; color: var(--text); cursor: pointer; }
  .attach input { display: none; }
  .multi { margin: 0; align-items: flex-end; background: var(--well); border: 1px solid var(--line); border-radius: 12px; padding: 6px; }
  .multi:focus-within { border-color: var(--lime-text); }
  textarea { flex: 1; min-width: 0; box-sizing: border-box; max-height: calc(8lh + 10px); resize: none; background: none; color: var(--text); border: 0; outline: 0; padding: 5px 8px; font: inherit; line-height: 1.45; scrollbar-width: thin; }
  .multi .attach { min-width: 32px; align-self: center; }
</style>
