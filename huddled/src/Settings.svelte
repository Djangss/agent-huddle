<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";
  import Icon from "./Icon.svelte";
  type S = { size: string; scale: number; sound: boolean; sound_volume: number; permission_timeout_secs: number; question_timeout_secs: number; auto_summary: boolean; game_mode: boolean; accent: string };
  let { fail }: { fail: (e: unknown) => void } = $props();
  let s = $state<S | null>(null);
  // The daemon re-sends the whole config after every write, so the tray, Ctrl+= and edge drags show up here too.
  onMount(() => {
    invoke<S>("get_settings").then((v) => (s = v));
    const un = listen<S>("config", (e) => (s = e.payload));
    return () => void un.then((f) => f());
  });
  const set = (key: string, value: unknown) => invoke("set_setting", { key, value: String(value) }).catch(fail);
  const sizes = ["compact", "wide", "big", "huge", "custom"];
</script>

{#if s}
  <div class="settings">
    <label>Size
      <select value={s.size} onchange={(e) => set("size", e.currentTarget.value)}>{#each sizes as z}<option value={z}>{z[0].toUpperCase() + z.slice(1)}</option>{/each}</select>
    </label>
    <label>Scale <output>{s.scale}</output>
      <input type="range" min="0.75" max="1.5" step="0.05" value={s.scale} onchange={(e) => set("scale", e.currentTarget.value)} />
    </label>
    <label class="row">Sound <input type="checkbox" checked={s.sound} onchange={(e) => set("sound", e.currentTarget.checked)} /></label>
    <label>Volume <output>{s.sound_volume}</output>
      <input type="range" min="0" max="1" step="0.05" value={s.sound_volume} onchange={(e) => set("sound_volume", e.currentTarget.value)} />
    </label>
    <label class="row">Permission wait (s) <input type="number" min="5" max="125" value={s.permission_timeout_secs} onchange={(e) => set("permission_timeout_secs", e.currentTarget.value)} /></label>
    <label class="row">Question wait (s) <input type="number" min="5" max="125" value={s.question_timeout_secs} onchange={(e) => set("question_timeout_secs", e.currentTarget.value)} /></label>
    <label class="row">Auto summary <input type="checkbox" checked={s.auto_summary} onchange={(e) => set("auto_summary", e.currentTarget.checked)} /></label>
    <label class="row">Game mode <input type="checkbox" checked={s.game_mode} onchange={(e) => set("game_mode", e.currentTarget.checked)} /></label>
    <label class="row">Accent color <input type="color" value={s.accent} onchange={(e) => set("accent", e.currentTarget.value)} /></label>
    <button onclick={() => invoke("open_config").catch(fail)}><Icon name="pencil-square" size={14} /> Edit config file</button>
  </div>
{/if}

<style>
  .settings { display: flex; flex-direction: column; gap: 8px; padding: 0 12px; min-height: 0; overflow-y: auto; scrollbar-width: thin; }
  label { display: flex; flex-direction: column; gap: 2px; background: #111; border-radius: 8px; padding: 6px 10px; }
  label.row { flex-direction: row; align-items: center; justify-content: space-between; }
  output { color: var(--muted); margin-left: 6px; }
  select, input[type="number"] { background: var(--card); color: var(--text); border: 0; border-radius: 6px; padding: 3px 6px; font: inherit; }
  input[type="number"] { width: 64px; }
  input[type="range"], input[type="checkbox"], input[type="color"] { accent-color: var(--lime); }
  input[type="color"] { width: 36px; height: 22px; padding: 0; border: 0; background: none; }
  button { display: inline-flex; align-items: center; gap: 6px; align-self: flex-start; background: var(--card); color: var(--text); border: 0; border-radius: 8px; padding: 4px 10px; font: inherit; cursor: pointer; }
  button:hover { color: var(--lime); }
</style>
