<script lang="ts">
  import { invoke } from "./transport";
  import { cubicOut } from "svelte/easing";
  import { fade, fly } from "svelte/transition";
  import { detailView } from "./detail";
  import { quiet } from "./pop";
  import type { Session } from "./types";
  // Web: model (buttons, on tap) and effort (slider, on release) of this session. The names match huddle-core's switch.rs.
  let { s, done }: { s: Session; done: () => void } = $props();
  // Codex: its picker's models (huddle-core's codex_models) and the efforts on that picker's first page.
  const codex = $derived(s.agent === "codex");
  let codexModels = $state<{ slug: string; name: string }[]>([]);
  $effect(() => {
    if (codex) invoke<{ slug: string; name: string }[]>("codex_models").then((m) => (codexModels = m));
  });
  const MODELS = $derived(codex ? codexModels.map((m) => m.slug) : ["haiku", "sonnet", "opus"]);
  const EFFORTS = $derived(codex ? ["low", "medium", "high", "xhigh"] : ["low", "medium", "high", "xhigh", "max"]);
  const label = (m: string) => codexModels.find((c) => c.slug === m)?.name ?? cap(m);
  let want = $state<{ model?: string; effort?: string } | null>(null); // being sent
  let drag = $state<number | null>(null); // slider position while the finger is down
  let note = $state<{ text: string; tone: "ok" | "bad" } | null>(null);
  const free = $derived(detailView(s).reply);
  const model = $derived(want?.model ?? (codex ? s.model ?? undefined : MODELS.find((m) => s.model?.toLowerCase().includes(m))));
  const effort = $derived(drag != null ? EFFORTS[drag] : (want?.effort ?? s.effort));
  const at = $derived(Math.max(0, EFFORTS.indexOf(effort ?? "medium")));
  const cap = (t: string) => t[0].toUpperCase() + t.slice(1);
  async function set(w: { model?: string; effort?: string }) {
    drag = null;
    if (w.model ? w.model === model : w.effort === s.effort) return;
    const what = w.model ? label(w.model) : `${w.effort} effort`;
    want = w;
    note = null;
    try {
      await invoke("set_model", { id: s.id, ...w });
      note = { text: `Switched to ${what} for this session.`, tone: "ok" };
    } catch (e) {
      note = { text: `Couldn't switch to ${what}: ${e}`, tone: "bad" };
    }
    want = null;
  }
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && (e.stopPropagation(), done())} />
<button class="shade" aria-label="Close" onclick={done} transition:fade={{ duration: quiet() ? 0 : 150 }}></button>
<div class="sheet" role="dialog" aria-label="Model and effort" transition:fly={{ y: 300, duration: quiet() ? 0 : 220, easing: cubicOut }}>
  <button class="grab" aria-label="Close" onclick={done}></button>
  <fieldset disabled={!free || !!want}>
    <div class="lab">Model</div>
    <div class="models" class:many={codex}>
      {#each MODELS as m (m)}<button aria-pressed={m === model} onclick={() => set({ model: m })}>{label(m)}</button>{/each}
    </div>
    <div class="lab"><label for="effort">Effort</label><output for="effort">{effort ?? "unknown"}</output></div>
    <input id="effort" type="range" min="0" max={EFFORTS.length - 1} step="1" value={at} aria-valuetext={effort ?? "unknown"} style:--p="{(at * 100) / (EFFORTS.length - 1)}%"
      oninput={(e) => (drag = +e.currentTarget.value)} onchange={(e) => set({ effort: EFFORTS[+e.currentTarget.value] })} />
    <div class="stops" aria-hidden="true">{#each EFFORTS as l (l)}<span class:on={l === effort}>{l}</span>{/each}</div>
  </fieldset>
  <p class={note?.tone} role="status">
    {#if want}Switching…{:else if note}{note.text}{:else if !free}The agent is busy or waiting for an answer. You can switch when it is done.{:else if codex}This session only: your Codex default stays.{:else}This session only. After a model switch, the next reply costs more: the whole conversation is read again.{/if}
  </p>
</div>

<style>
  .shade { position: fixed; inset: 0; z-index: 29; border: 0; background: rgba(0, 0, 0, 0.65); }
  .sheet { position: fixed; inset: auto 0 0; z-index: 30; box-sizing: border-box; max-width: 480px; margin: 0 auto; background: var(--card); color: var(--text); border-radius: 22px 22px 0 0; padding: 4px 18px calc(18px + env(safe-area-inset-bottom, 0px)); box-shadow: 0 -8px 28px rgba(0, 0, 0, 0.55); }
  button { font: inherit; color: inherit; cursor: pointer; }
  .grab { display: block; width: 100%; height: 28px; background: none; border: 0; padding: 0; }
  .grab::before { content: ""; display: block; width: 40px; height: 4px; border-radius: 4px; background: #555; margin: auto; }
  fieldset { border: 0; margin: 0; padding: 0; min-width: 0; }
  fieldset:disabled { opacity: 0.4; }
  fieldset:disabled * { cursor: default; }
  .lab { display: flex; justify-content: space-between; margin: 10px 0 8px; font-size: 15px; font-weight: 600; }
  output { color: var(--lime); }
  .models { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 6px; }
  .models button { min-height: 52px; border: 0; border-radius: 12px; background: #333; font-size: 15px; font-weight: 500; padding: 0; }
  .many button { min-height: 44px; font-size: 13px; padding: 0 4px; }
  .models button[aria-pressed="true"] { background: var(--lime); color: #111; font-weight: 700; }
  input { appearance: none; display: block; width: 100%; height: 44px; margin: 0; background: none; cursor: pointer; touch-action: pan-y; }
  input::-webkit-slider-runnable-track { height: 8px; border-radius: 8px; background: linear-gradient(90deg, var(--lime) var(--p), #444 var(--p)); }
  input::-moz-range-track { height: 8px; border-radius: 8px; background: linear-gradient(90deg, var(--lime) var(--p), #444 var(--p)); }
  input::-webkit-slider-thumb { -webkit-appearance: none; width: 28px; height: 28px; margin-top: -10px; border: 0; border-radius: 50%; background: #fff; box-shadow: 0 2px 8px rgba(0, 0, 0, 0.5); }
  input::-moz-range-thumb { width: 28px; height: 28px; border: 0; border-radius: 50%; background: #fff; }
  .stops { display: flex; justify-content: space-between; font-size: 13px; color: var(--muted); }
  .stops span { width: 48px; text-align: center; }
  .stops span:first-child { text-align: left; }
  .stops span:last-child { text-align: right; }
  .stops .on { color: var(--text); font-weight: 600; }
  p { min-height: 40px; margin: 12px 0 0; font-size: 14px; line-height: 1.4; color: var(--muted); overflow-wrap: anywhere; }
  p.ok { color: var(--done); }
  p.bad { color: #ff8a80; }
</style>
