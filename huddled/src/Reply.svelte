<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import type { Session } from "./types";
  import { ui } from "./ui.svelte";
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
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions, a11y_no_noninteractive_element_interactions -->
<form class="reply" onclick={(e) => e.stopPropagation()} onsubmit={(e) => (e.preventDefault(), typed.trim() && send())}>
  <input bind:value={typed} placeholder={hint} title={hint} onkeydown={(e) => e.key === "ArrowUp" && !typed && ui.last && (e.preventDefault(), (typed = ui.last))} {@attach (el) => { if (focus) el.focus(); }} />
  <button disabled={!typed.trim()}>Send</button>
</form>

<style>
  .reply { display: flex; gap: 6px; margin-top: 8px; }
  input { flex: 1; min-width: 0; background: #111; color: var(--text); border: 1px solid #333; border-radius: 6px; padding: 4px 8px; font: inherit; font-size: 12px; }
  button { background: var(--lime); color: #111; border: 0; border-radius: 999px; padding: 4px 12px; font: inherit; font-size: 12px; font-weight: 600; cursor: pointer; }
  button:disabled { opacity: 0.4; cursor: default; }
</style>
