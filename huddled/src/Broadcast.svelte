<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import Icon from "./Icon.svelte";
  import type { Session } from "./types";
  import { ui } from "./ui.svelte";
  let { sessions, fail }: { sessions: Session[]; fail: (e: unknown) => void } = $props();
  const plural = (n: number) => `${n} session${n === 1 ? "" : "s"}`;

  // Send to all: who takes it is the daemon's rule (takes_broadcast); asked again whenever the sessions change.
  let targets = $state<string[]>([]);
  $effect(() => {
    void sessions.length; // re-run on every sessions update (the array is replaced each time)
    invoke<string[]>("broadcast_targets").then((v) => (targets = v)).catch(fail);
  });
  let typed = $state("");
  let note = $state("");
  const send = () => {
    const text = typed;
    typed = ""; // cleared before the call so Enter + Send cannot send it twice
    const working = new Set(sessions.filter((s) => s.state === "working").map((s) => s.id));
    invoke<string[]>("say_all", { text })
      .then((ids) => {
        ui.last = text;
        for (const id of ids) if (working.has(id)) ui.queued[id] = true;
        const q = ids.filter((id) => working.has(id)).length;
        note = `Sent to ${plural(ids.length)}${q ? `, ${q} queued until their step ends` : ""}${ids.length < targets.length ? `, ${targets.length - ids.length} failed` : ""}`;
      })
      .catch((e) => ((typed = text), fail(e)));
  };

  // Standing instruction: the hook adds it to every prompt of every session, also ones started later.
  let standing = $state("");
  let saved = $state("");
  onMount(() => void invoke<string>("get_instruction").then((t) => (standing = saved = t)).catch(fail));
  const save = (text: string) => invoke("set_instruction", { text }).then(() => (standing = saved = text.trim())).catch(fail);
</script>

<div class="broadcast">
  <form class="item" onsubmit={(e) => (e.preventDefault(), typed.trim() && targets.length && send())}>
    <span class="head"><span class="name"><Icon name="user-group" size={14} /> Send to all</span><span class="val">{plural(targets.length)}</span></span>
    <div class="line">
      <input bind:value={typed} placeholder="Message for every agent…" title="Typed into every session in tmux, at its prompt or mid-turn (queued, nothing is interrupted). Sessions with a dialog open are skipped." onkeydown={(e) => e.key === "ArrowUp" && !typed && ui.last && (e.preventDefault(), (typed = ui.last))} {@attach (el) => el.focus()} />
      <button class="go" disabled={!typed.trim() || !targets.length}>Send</button>
    </div>
    {#if note}<span class="note" aria-live="polite">{note}</span>{/if}
  </form>
  <form class="item" onsubmit={(e) => (e.preventDefault(), save(standing))}>
    <span class="head"><span class="name"><Icon name="document-text" size={14} /> Standing instruction</span><span class="val">{saved ? "On" : "Off"}</span></span>
    <textarea bind:value={standing} rows="4" maxlength="2000" placeholder="E.g. Keep going on your own; only stop for a decision only I can make."></textarea>
    <span class="note">Added to every prompt in every session, including new ones.</span>
    <div class="line end">
      {#if saved}<button type="button" class="clear" onclick={() => save("")}>Clear</button>{/if}
      <button class="go" disabled={standing.trim() === saved}>Save</button>
    </div>
  </form>
</div>

<style>
  .broadcast { display: flex; flex-direction: column; gap: 6px; padding: 0 12px 8px; min-height: 0; overflow-y: auto; scrollbar-width: thin; }
  .item { display: flex; flex-direction: column; gap: 6px; background: #111; border-radius: 8px; padding: 8px 10px; }
  .head { display: flex; justify-content: space-between; align-items: baseline; }
  .name { display: inline-flex; align-items: center; gap: 6px; }
  .val, .note { color: var(--muted); font-size: 12px; }
  .line { display: flex; gap: 6px; }
  .line.end { justify-content: flex-end; }
  input, textarea { flex: 1; min-width: 0; background: var(--card); color: var(--text); border: 1px solid #333; border-radius: 6px; padding: 4px 8px; font: inherit; font-size: 12px; }
  textarea { resize: vertical; }
  button { border: 0; border-radius: 999px; padding: 4px 12px; font: inherit; font-size: 12px; cursor: pointer; }
  .go { background: var(--lime); color: #111; font-weight: 600; }
  .go:disabled { opacity: 0.4; cursor: default; }
  .clear { background: var(--card); color: var(--text); }
  .clear:hover { color: var(--lime); }
</style>
