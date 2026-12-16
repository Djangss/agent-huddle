<script lang="ts">
  import { invoke } from "./transport";
  import type { Session } from "./types";
  import { ui } from "./ui.svelte";
  // The agent's open PR: hand it a CI failure. Everything here comes from GitHub: plain text, never HTML.
  let { s, fail }: { s: Session; fail?: (e: unknown) => void } = $props();
  const v = $derived(s.pr_watch.view?.state === "open" ? s.pr_watch.view : null);
  const can = $derived(!!s.tmux_pane && !s.voice); // we can type into it
  let busy = $state(false);
  const send = (cmd: string, args: object = {}) => {
    busy = true;
    invoke<boolean>(cmd, { id: s.id, ...args })
      .then((queued) => (ui.sent = { id: s.id, queued }), (e) => fail?.(e))
      .finally(() => (busy = false));
  };
  const auto = (e: Event & { currentTarget: HTMLInputElement }) => {
    const box = e.currentTarget;
    invoke("set_ci_auto", { id: s.id, on: box.checked }).catch((x) => ((box.checked = s.pr_watch.auto), fail?.(x)));
  };
</script>

{#if v && v.ci && can}
  <div class="pr-box">
    {#if v.ci === "failed"}
      <div class="line">
        <span class="bad">CI failed{v.failed.length ? `: ${v.failed.join(", ")}` : ""}</span>
        <button class="send" disabled={busy} onclick={() => send("send_ci")}>Send to agent</button>
      </div>
    {/if}
    <label title="At most 2 times per PR, then it alerts you"><input type="checkbox" checked={s.pr_watch.auto} onchange={auto} /> Send CI failures automatically</label>
  </div>
{/if}

<style>
  .pr-box { display: flex; flex-direction: column; gap: 6px; background: #111; border-radius: 8px; padding: 8px 10px; font-size: 12px; }
  .line { display: flex; align-items: center; gap: 8px; min-width: 0; }
  .line > span { flex: 1; min-width: 0; overflow-wrap: anywhere; }
  .bad { color: #ef5350; }
  label { display: flex; align-items: center; gap: 6px; color: var(--muted); cursor: pointer; }
  input { accent-color: var(--lime); margin: 0; flex: none; }
  button { flex: none; background: #333; color: var(--text); border: 0; border-radius: 999px; padding: 4px 12px; font: inherit; cursor: pointer; transition: filter 150ms ease-out; }
  button:hover:not(:disabled) { filter: brightness(1.25); }
  button:disabled { opacity: 0.5; cursor: default; }
  .send { background: var(--lime); color: #111; font-weight: 600; }
  @media (pointer: coarse) { button { padding: 8px 14px; } label { min-height: 36px; } }
</style>
