<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import type { Session } from "./types";
  import { ui } from "./ui.svelte";
  import { untrack } from "svelte";
  let { s, fail, focus = false, hint = "Reply…" }: { s: Session; fail: (e: unknown) => void; focus?: boolean; hint?: string } = $props();
  let typed = $state("");
  const send = () => {
    const text = typed;
    typed = ""; // cleared before the call so Enter + Send cannot send it twice
    const queued = s.state === "working"; // Claude Code holds it until the current step ends
    invoke("say", { id: s.id, text })
      .then(() => ((ui.last = text), (ui.sent = { id: s.id, queued }), queued && (ui.queued[s.id] = true)))
      .catch((e) => ((typed = text), fail(e)));
  };
  // Attachments go in as paths: Claude Code reads the file itself. Quoted when they hold a space (tested in a live pane).
  let field: HTMLInputElement;
  const insert = (paths: string[]) => {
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
    Promise.all(imgs.map(async (f) => invoke<string>("save_paste", new Uint8Array(await f.arrayBuffer()), { headers: { "x-mime": f.type } }))).then(insert, fail);
  };
  // Files dropped on this session's card (App routes the drop here).
  $effect(() => {
    const d = ui.drop;
    if (d?.id === s.id) (ui.drop = null), untrack(() => insert(d.paths));
  });
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions, a11y_no_noninteractive_element_interactions -->
<form class="reply" onclick={(e) => e.stopPropagation()} onsubmit={(e) => (e.preventDefault(), typed.trim() && send())}>
  <input bind:this={field} bind:value={typed} onpaste={paste} placeholder={hint} title={hint} onkeydown={(e) => e.key === "ArrowUp" && !typed && ui.last && (e.preventDefault(), (typed = ui.last))} {@attach (el) => { if (focus) el.focus(); }} />
  <button disabled={!typed.trim()}>Send</button>
</form>

<style>
  .reply { display: flex; gap: 6px; margin-top: 8px; }
  input { flex: 1; min-width: 0; background: #111; color: var(--text); border: 1px solid #333; border-radius: 6px; padding: 4px 8px; font: inherit; font-size: 12px; }
  button { background: var(--lime); color: #111; border: 0; border-radius: 999px; padding: 4px 12px; font: inherit; font-size: 12px; font-weight: 600; cursor: pointer; }
  button:disabled { opacity: 0.4; cursor: default; }
</style>
