<script lang="ts">
  import { invoke, web } from "./transport";
  import Icon from "./Icon.svelte";
  import type { Session } from "./types";
  import { ui, setDraft, history, pushHistory } from "./ui.svelte";
  import { untrack } from "svelte";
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
    if (menu(e)) return true;
    const up = e.key === "ArrowUp" && (!typed || back >= 0), down = e.key === "ArrowDown" && back >= 0, h = history(s.id);
    if (!(up || down) || (up && !h.length)) return false;
    e.preventDefault();
    back = Math.max(-1, Math.min(h.length - 1, back + (up ? 1 : -1)));
    typed = h[back] ?? "";
    return true;
  };
  // multi: grows to 8 lines, Enter sends, Shift+Enter starts a line.
  const keys = (e: KeyboardEvent) => {
    if (menu(e)) return;
    if (e.key === "Enter" && !e.shiftKey && !e.isComposing) e.preventDefault(), typed.trim() && send();
    else recall(e);
  };
  const grow = (el: HTMLTextAreaElement) => {
    void typed;
    el.style.height = "auto";
    el.style.height = `${el.scrollHeight}px`;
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
  // Files dropped on this session's card (App routes the drop here).
  $effect(() => {
    const d = ui.drop;
    if (d?.id === s.id) (ui.drop = null), untrack(() => insert(d.paths));
  });
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions, a11y_no_noninteractive_element_interactions -->
<form class="reply" class:multi onclick={(e) => e.stopPropagation()} onsubmit={(e) => (e.preventDefault(), typed.trim() && send())}>
  {#if multi}<textarea bind:this={field} bind:value={typed} rows="1" onpaste={paste} onfocus={() => (focused = true)} onblur={() => ((focused = false), ui.reply === s.id && (ui.reply = null))} placeholder={hint} aria-label={hint} title="Enter sends, Shift+Enter starts a new line" onkeydown={keys} {@attach (el) => { if (focus) el.focus(); }} {@attach grow}></textarea>
  {:else}<input bind:this={field} bind:value={typed} onpaste={paste} onfocus={() => (focused = true)} onblur={() => (focused = false)} placeholder={hint} title={hint} onkeydown={recall} {@attach (el) => { if (focus) el.focus(); }} />{/if}
  {#if web}<label class="attach" title="Attach photos or files" aria-label="Attach photos or files"><Icon name="paper-clip" size={18} /><input type="file" multiple onchange={pick} /></label>{/if}
  <button disabled={!typed.trim()}>Send</button>
  {#if open}
    <ul class="slash" role="listbox" aria-label="Commands" onmousedown={(e) => e.preventDefault()}>
      {#each matches as c, i (c.name)}
        <li role="option" aria-selected={i === active} class:on={i === active} title={c.route === "terminal" ? "Opens a menu: use it in the session's terminal" : undefined} {@attach (el) => { if (i === active) el.scrollIntoView({ block: "nearest" }); }} onmousedown={(e) => (e.preventDefault(), choose(c))}><b>{c.name}</b><span>{c.description}</span>{#if c.route === "terminal"}<i>terminal</i>{:else if c.route === "args"}<i>pick</i>{/if}</li>
      {/each}
    </ul>
  {/if}
</form>

<style>
  .slash { position: absolute; left: 0; right: 0; bottom: 100%; margin: 0 0 4px; padding: 4px; list-style: none; z-index: 5; max-height: min(60vh, 260px); overflow-y: auto; overscroll-behavior: contain; scrollbar-width: thin; background: var(--card); border: 1px solid var(--line); box-shadow: 0 6px 20px #000c; border-radius: 10px; }
  .slash li { display: flex; gap: 8px; align-items: baseline; padding: 6px 8px; border-radius: 6px; font-size: 12px; cursor: pointer; min-height: 20px; }
  .slash li.on { background: var(--lift); outline: 1px solid var(--lime); }
  .slash b { color: var(--lime-text); font-weight: 600; white-space: nowrap; }
  .slash span { flex: 1; color: var(--soft); min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .slash i { font-style: normal; font-size: 10px; color: var(--soft); background: var(--btn); border-radius: 4px; padding: 1px 5px; white-space: nowrap; }
  .reply { position: relative; display: flex; gap: 6px; margin-top: 8px; }
  input { flex: 1; min-width: 0; background: var(--well); color: var(--text); border: 1px solid var(--line); border-radius: 6px; padding: 4px 8px; font: inherit; font-size: 12px; }
  button { background: var(--lime); color: var(--on-lime); border: 0; border-radius: 999px; padding: 4px 12px; font: inherit; font-size: 12px; font-weight: 600; cursor: pointer; }
  .attach { display: grid; place-items: center; min-width: 44px; color: var(--text); cursor: pointer; }
  .attach input { display: none; }
  .multi { margin: 0; align-items: flex-end; background: var(--well); border: 1px solid var(--line); border-radius: 12px; padding: 6px; }
  .multi:focus-within { border-color: var(--lime); }
  textarea { flex: 1; min-width: 0; box-sizing: border-box; max-height: calc(8lh + 10px); resize: none; background: none; color: var(--text); border: 0; outline: 0; padding: 5px 8px; font: inherit; line-height: 1.45; scrollbar-width: thin; }
  .multi button { border-radius: 8px; padding: 6px 14px; font-size: 14px; }
  .multi .attach { min-width: 32px; align-self: center; }
  button:disabled { opacity: 0.4; cursor: default; }
</style>
