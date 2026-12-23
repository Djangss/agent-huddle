<script lang="ts">
  import { invoke } from "./transport";
  import { onMount } from "svelte";
  import Icon from "./Icon.svelte";
  import AgentName from "./AgentName.svelte";
  import Mascot from "./Mascot.svelte";
  import { nick } from "./names";
  import { md } from "./md";
  import type { Session } from "./types";
  let { fail, done }: { fail: (e: unknown) => void; done: () => void } = $props();
  let list = $state<Session[]>([]);
  let sums = $state<Record<string, string>>({});
  let busy = $state<Record<string, boolean>>({});
  onMount(() => void invoke<Session[]>("get_recent").then((l) => (list = l)).catch(fail));
  const age = (t: number | null) => {
    const m = Math.floor((Date.now() / 1000 - (t ?? 0)) / 60);
    return m < 1 ? "just now" : m < 60 ? `${m} min ago` : m < 1440 ? `${Math.floor(m / 60)} h ago` : `${Math.floor(m / 1440)} d ago`;
  };
  async function summarize(id: string) {
    busy[id] = true;
    await invoke<string>("summarize", { id }).then((t) => (sums[id] = t), (e) => fail(e));
    busy[id] = false;
  }
  // Same launcher as New session: `claude --resume <id>` in its own tmux session, in the original directory.
  const resume = (s: Session) => invoke("new_session", { dir: s.start_cwd ?? s.cwd, model: "", prompt: "", resume: s.id, agent: s.agent }).then(done, fail);
</script>

<div class="recent">
  {#each list as s (s.id)}
    <div class="box">
      <div class="t" title={s.cwd}><Mascot id={s.id} {s} state="done" size={18} /><AgentName {s}>{nick(s)}</AgentName><span class="what">{s.task ? `${s.dir} · ${s.task}` : s.dir}</span></div>
      <div class="age">{age(s.ended_at)}</div>
      {#if sums[s.id]}<div class="sum md">{@html md(sums[s.id])}</div>{/if}
      <div class="btns">
        <button class="btn" disabled={busy[s.id]} onclick={() => summarize(s.id)}><Icon name={busy[s.id] ? "arrow-path" : "sparkles"} size={14} /> Summarize</button>
        <button class="btn" onclick={() => resume(s)}><Icon name="arrow-path" size={14} /> Resume</button>
      </div>
    </div>
  {:else}
    <div class="empty">No ended sessions yet</div>
  {/each}
</div>

<style>
  .recent { display: flex; flex-direction: column; gap: 8px; padding: 0 12px; min-height: 0; overflow-y: auto; scrollbar-width: thin; user-select: text; }
  .t { display: flex; align-items: center; gap: 6px; font-weight: 700; white-space: nowrap; }
  .t > :global(*) { flex: none; }
  .t > .what { flex: 0 1 auto; min-width: 0; overflow: hidden; text-overflow: ellipsis; color: var(--soft); font-weight: 400; }
  .age { color: var(--muted); }
  .sum { margin-top: 4px; }
  .btns { display: flex; gap: 6px; margin-top: 6px; }
  .empty { color: var(--muted); text-align: center; padding: 24px 0; }
</style>
