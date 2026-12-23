<script lang="ts">
  import { ciWord } from "./detail";
  import { invoke } from "./transport";
  import type { PrView, PrWatch, Session } from "./types";
  import { ui } from "./ui.svelte";
  // One open PR of the agent: what merging it brings; hand the agent a CI failure, or the review comments you pick; or merge it. Everything here comes from GitHub: plain text, never HTML.
  let { s, w, v, fail }: { s: Session; w: PrWatch; v: PrView; fail?: (e: unknown) => void } = $props();
  const can = $derived(!!s.tmux_pane && !s.voice); // we can type into it
  let busy = $state(false);
  let ticked = $state<string[]>([]);
  // A comment that changed has a new id: it has to be read and picked again.
  const picked = $derived(v.comments.map((c) => c.id).filter((id) => ticked.includes(id)));
  // Merging needs a second click within 3 s, on the same commit: a push in between disarms it.
  let armed = $state("");
  let timer: ReturnType<typeof setTimeout>;
  let merging = $state(false);
  const [repo, number] = $derived([v.url.split("/").slice(3, 5).join("/"), v.url.split("/").at(-1)]);
  function merge(sha: string) {
    clearTimeout(timer);
    if (armed !== sha) {
      armed = sha;
      timer = setTimeout(() => (armed = ""), 3000);
      return;
    }
    armed = "";
    merging = true;
    invoke("merge_pr", { id: s.id, url: v.url, sha }).catch((e) => fail?.(e)).finally(() => (merging = false));
  }
  const send = (cmd: string, args: object = {}, then = () => {}) => {
    busy = true;
    invoke<boolean>(cmd, { id: s.id, url: v.url, ...args })
      .then((queued) => ((ui.sent = { id: s.id, queued }), then()), (e) => fail?.(e))
      .finally(() => (busy = false));
  };
  const auto = (e: Event & { currentTarget: HTMLInputElement }) => {
    const box = e.currentTarget;
    invoke("set_ci_auto", { id: s.id, on: box.checked }).catch((x) => ((box.checked = w.auto), fail?.(x)));
  };
</script>

<div class="pr-box" data-url={v.url}>
  <div class="what">
    <b>#{number} {v.title}</b>
    <span class="place">{[`${repo} into ${v.base}`, v.files ? `${v.files} file${v.files > 1 ? "s" : ""}` : ""].filter(Boolean).join(" · ")}{#if v.files}&nbsp;<span class="add">+{v.added}</span> <span class="del">−{v.removed}</span>{/if}</span>
    {#if v.summary}<span class="text">{v.summary}</span>{/if}
  </div>
  {#if v.ci === "failed" && can}
    <div class="line">
      <span class="bad">CI failed{v.failed.length ? `: ${v.failed.join(", ")}` : ""}</span>
      <button class="send" disabled={busy} onclick={() => send("send_ci")}>Send to agent</button>
    </div>
  {/if}
  {#if v.ci && can}<label title="At most 2 times per PR, then it alerts you"><input type="checkbox" checked={w.auto} onchange={auto} /> Send CI failures automatically</label>{/if}
  {#if v.comments.length}
    <div class="line">
      <span>Review comments{v.threads > v.comments.length ? ` (last ${v.comments.length})` : ""}</span>
      {#if can}
        <button disabled={busy} onclick={() => (ticked = picked.length === v.comments.length ? [] : v.comments.map((c) => c.id))}>{picked.length === v.comments.length ? "None" : "All"}</button>
        <button class="send" disabled={busy || !picked.length} onclick={() => send("send_review", { ids: picked }, () => (ticked = []))}>Send {picked.length || ""} to agent</button>
      {/if}
    </div>
    <ul>
      {#each v.comments as c (c.id)}
        <li><label class="comment">
          {#if can}<input type="checkbox" value={c.id} bind:group={ticked} />{/if}
          <span><b>{c.author}</b> <span class="place">{c.place || "requested changes"}</span><span class="text">{c.text}</span></span>
        </label></li>
      {/each}
    </ul>
  {/if}
  {#if v.merge}
    <!-- What gets merged is text, not a tooltip: a phone has no hover. -->
    <div class="line ready">
      <span class="place">{[v.merge, `commit ${v.sha.slice(0, 7)}`, ciWord(v)].filter(Boolean).join(" · ")}</span>
      <button class="merge" class:armed={armed === v.sha} disabled={merging} onclick={() => merge(v.sha)}>{merging ? "Merging…" : armed === v.sha ? `Confirm merge #${number}` : "Merge"}</button>
    </div>
  {:else if v.block}
    <span class="place">Can't merge: {v.block}</span>
  {/if}
</div>

<style>
  .pr-box { display: flex; flex-direction: column; gap: 6px; background: var(--well); border-radius: 8px; padding: 8px 10px; font-size: 12px; }
  .line { display: flex; align-items: center; gap: 8px; min-width: 0; }
  .line > span { flex: 1; min-width: 0; overflow-wrap: anywhere; }
  .bad { color: var(--bad-text); }
  label { display: flex; align-items: center; gap: 6px; color: var(--muted); cursor: pointer; }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 6px; max-height: 40vh; overflow-y: auto; scrollbar-width: thin; }
  .comment { align-items: flex-start; color: var(--text); }
  .comment > span { min-width: 0; overflow-wrap: anywhere; user-select: text; }
  .place { color: var(--muted); }
  .text { display: block; white-space: pre-wrap; }
  input { accent-color: var(--lime); margin: 0; flex: none; }
  button { flex: none; background: var(--btn); color: var(--text); border: 0; border-radius: 999px; padding: 4px 12px; font: inherit; cursor: pointer; transition: filter 150ms ease-out; }
  button:hover:not(:disabled) { filter: brightness(1.25); }
  button:disabled { opacity: 0.5; cursor: default; }
  .what { display: flex; flex-direction: column; gap: 2px; overflow-wrap: anywhere; user-select: text; }
  .add { color: var(--ok); }
  .del { color: var(--bad-text); }
  .ready { user-select: text; }
  .merge.armed { background: var(--danger); color: #fff; box-shadow: 0 0 0 2px #fff3; }
  .send { background: var(--lime); color: var(--on-lime); font-weight: 600; }
  @media (pointer: coarse) { button { padding: 8px 14px; } label { min-height: 36px; } }
</style>
