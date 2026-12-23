<script lang="ts">
  import { distinct } from "./detail";
  import { invoke } from "./transport";
  import type { Changes, Session } from "./types";
  // The folder's diff against the default branch, read when the fold opens and again after each turn while it is open.
  // Lines are plain text, never HTML: an agent wrote these files.
  let { s }: { s: Session } = $props();
  let open = $state(false);
  let got = $state<Changes | null>(null);
  let err = $state("");
  const busy = $derived(s.state === "working");
  // Git lists a file twice when it became a link, or left git and stayed in the folder.
  const keys = $derived(distinct(got?.files.map((f) => f.path) ?? []));
  $effect(() => {
    void busy;
    if (!open) return;
    let live = true; // a slow answer must not replace a newer one
    invoke<Changes>("changes", { id: s.id }).then((c) => live && ((got = c), (err = "")), (e) => live && ((got = null), (err = String(e))));
    return () => void (live = false);
  });
  const sum = (k: "add" | "del") => got?.files.reduce((n, f) => n + f[k], 0) ?? 0;
  const tone = (l: string) => (l[0] === "+" ? "add" : l[0] === "-" ? "del" : l.startsWith("@@") ? "hunk" : "");
</script>

<details class="changes" bind:open>
  <summary>Changes{#if got}{" "}({got.files.length}{got.cut ? "+" : ""}) <span class="add">+{sum("add")}</span> <span class="del">−{sum("del")}</span>{/if}</summary>
  {#if err}<div class="note">{err}</div>
  {:else if !got}<div class="note reading">Reading…</div>
  {:else}
    <div class="note">{got.files.length ? `Compared with ${got.base}, uncommitted work included` : `No changes compared with ${got.base}`}</div>
    {#each got.files as f, i (keys[i])}
      <details class="file">
        <summary title={f.path}><span class="path">{f.path}</span><span class="add">+{f.add}</span> <span class="del">−{f.del}</span></summary>
        <pre>{#each f.lines as l}<span class={tone(l)}>{l || " "}</span>{/each}{#if f.cut}<span class="hunk">… more lines, open the file to see them</span>{/if}</pre>
      </details>
    {/each}
    {#if got.cut}<div class="note">Only part of a large diff is shown</div>{/if}
  {/if}
</details>

<style>
  summary { color: var(--muted); font-size: 11px; cursor: pointer; margin-bottom: 4px; }
  summary:hover { color: var(--text); }
  .note { color: var(--muted); font-size: 11px; margin-bottom: 4px; }
  .file { background: var(--well); border-radius: 8px; padding: 4px 8px; margin-bottom: 4px; }
  .file summary { display: flex; align-items: center; gap: 6px; margin: 0; font-size: 12px; color: var(--text); }
  .path { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; direction: rtl; text-align: left; unicode-bidi: plaintext; }
  pre { margin: 4px 0 0; max-height: 50vh; overflow: auto; font: 11px/1.5 "JetBrains Mono", monospace; user-select: text; scrollbar-width: thin; }
  pre span { display: block; width: max-content; min-width: 100%; }
  .add { color: var(--ok); }
  .del { color: var(--bad-text); }
  .hunk { color: var(--muted); }
  @media (pointer: coarse) { .file summary { min-height: 36px; } }
</style>
