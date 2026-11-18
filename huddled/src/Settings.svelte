<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";
  import Icon from "./Icon.svelte";
  type S = { size: string; width: number; height: number; scale: number; sound: boolean; sound_volume: number; permission_timeout_secs: number; question_timeout_secs: number; auto_summary: boolean; game_mode: boolean; accent: string; sound_attention: string | null; sound_done: string | null };
  let { fail }: { fail: (e: unknown) => void } = $props();
  let s = $state<S | null>(null);
  // The daemon re-sends the whole config after every write, so the tray, Ctrl+= and edge drags show up here too.
  onMount(() => {
    invoke<S>("get_settings").then((v) => (s = v));
    const un = listen<S>("config", (e) => (s = e.payload));
    return () => void un.then((f) => f());
  });
  const set = (key: string, value: unknown) => invoke("set_setting", { key, value: String(value) }).catch(fail);
  let sounds = $state<[string, string][]>([]);
  let open = $state<"" | "attention" | "done">("");
  const pick = (which: "attention" | "done", path: string | null) => { open = ""; invoke("set_sound", { attention: which === "attention", path }).catch(fail); };
  const toggleList = (which: "attention" | "done") => {
    open = open === which ? "" : which;
    if (open) invoke<[string, string][]>("list_sounds").then((v) => (sounds = v)).catch(fail);
  };
  const sizes = ["compact", "wide", "big", "huge", "custom"];
</script>

{#if s}
  <div class="settings">
    <div class="item">
      <span class="name">Size</span>
      <div class="seg">{#each sizes as z}<button class:on={s.size === z} onclick={() => set("size", z)}>{z[0].toUpperCase() + z.slice(1)}</button>{/each}</div>
      {#if s.size === "custom"}
        <div class="dims">
          <label>W <input type="number" min="240" max="2000" value={Math.round(s.width)} onchange={(e) => set("width", e.currentTarget.value)} /></label>
          <label>H <input type="number" min="160" max="3000" value={Math.round(s.height)} onchange={(e) => set("height", e.currentTarget.value)} /></label>
          <span class="unit">px</span>
        </div>
      {/if}
    </div>
    {@render slider("Scale", "scale", s.scale, 0.75, 1.5, 0.05, `${Math.round(s.scale * 100)} %`)}
    {@render toggle("Sound", "sound", s.sound)}
    {@render slider("Volume", "sound_volume", s.sound_volume, 0, 1, 0.05, `${Math.round(s.sound_volume * 100)} %`)}
    {@render soundRow("Attention sound", "attention", s.sound_attention)}
    {@render soundRow("Done sound", "done", s.sound_done)}
    {@render secs("Permission wait", "permission_timeout_secs", s.permission_timeout_secs)}
    {@render secs("Question wait", "question_timeout_secs", s.question_timeout_secs)}
    {@render toggle("Auto summary", "auto_summary", s.auto_summary)}
    {@render toggle("Game mode", "game_mode", s.game_mode)}
    <label class="item row"><span class="name">Accent color</span><input type="color" value={s.accent} onchange={(e) => set("accent", e.currentTarget.value)} /></label>
    <button class="edit" onclick={() => invoke("open_config").catch(fail)}><Icon name="pencil-square" size={14} /> Edit config file</button>
  </div>
{/if}

{#snippet slider(name: string, key: string, v: number, min: number, max: number, step: number, shown: string)}
  <label class="item">
    <span class="head"><span class="name">{name}</span><span class="val">{shown}</span></span>
    <input type="range" {min} {max} {step} value={v} style:--p="{((v - min) / (max - min)) * 100}%" onchange={(e) => set(key, e.currentTarget.value)} />
  </label>
{/snippet}

{#snippet soundRow(name: string, which: "attention" | "done", cur: string | null)}
  <div class="item">
    <span class="head"><span class="name">{name}</span>
      <button class="pick" onclick={() => toggleList(which)}>{cur ? (sounds.find((x) => x[1] === cur)?.[0] ?? cur.split("/").pop()?.replace(/\.[^.]+$/, "")) : "Default (thock)"} <Icon name="chevron-down" size={12} /></button>
    </span>
    {#if open === which}
      <ul class="sounds">
        <li class:on={!cur}><button class="opt" onclick={() => pick(which, null)}>Default (thock)</button></li>
        {#each sounds as [n, p]}
          <li class:on={p === cur}>
            <button class="opt" onclick={() => pick(which, p)}>{n}</button>
            <button class="play" aria-label="Play {n}" onclick={() => invoke("preview_sound", { path: p }).catch(fail)}><Icon name="play" size={12} /></button>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
{/snippet}

{#snippet secs(name: string, key: string, v: number)}
  <label class="item row"><span class="name">{name}</span><span class="num"><input type="number" min="5" max="125" value={Math.round(v)} onchange={(e) => set(key, e.currentTarget.value)} /> s</span></label>
{/snippet}

{#snippet toggle(name: string, key: string, on: boolean)}
  <label class="item row"><span class="name">{name}</span><input type="checkbox" class="switch" checked={on} onchange={(e) => set(key, e.currentTarget.checked)} /></label>
{/snippet}

<style>
  .settings { display: flex; flex-direction: column; gap: 6px; padding: 0 12px 8px; min-height: 0; overflow-y: auto; scrollbar-width: thin; }
  .item { display: flex; flex-direction: column; gap: 6px; background: #111; border-radius: 8px; padding: 8px 10px; }
  .item.row { flex-direction: row; align-items: center; justify-content: space-between; }
  .head { display: flex; justify-content: space-between; align-items: baseline; }
  .val { color: var(--muted); font-size: 12px; font-variant-numeric: tabular-nums; }
  /* size: segmented pills instead of a native <select> (unreadable with some GTK themes) */
  .seg { display: flex; flex-wrap: wrap; gap: 4px; }
  .seg button { flex: 1; background: var(--card); color: var(--text); border: 0; border-radius: 999px; padding: 4px 8px; font: inherit; font-size: 12px; cursor: pointer; }
  .seg button:hover { filter: brightness(1.25); }
  .seg button.on { background: var(--lime); color: #111; font-weight: 600; }
  .dims { display: flex; align-items: center; gap: 8px; color: var(--muted); font-size: 12px; }
  .dims label { display: flex; align-items: center; gap: 4px; }
  .dims input, .num input { width: 64px; background: var(--card); color: var(--text); border: 1px solid #333; border-radius: 6px; padding: 3px 6px; font: inherit; font-size: 12px; appearance: textfield; }
  .dims input::-webkit-inner-spin-button, .num input::-webkit-inner-spin-button { appearance: none; }
  .num { display: flex; align-items: center; gap: 4px; color: var(--muted); font-size: 12px; }
  .pick { display: inline-flex; align-items: center; gap: 4px; max-width: 60%; background: var(--card); color: var(--text); border: 0; border-radius: 999px; padding: 3px 8px; font: inherit; font-size: 12px; cursor: pointer; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .pick:hover, .play:hover { filter: brightness(1.25); }
  /* gutter + right padding: the (overlay) scrollbar must not cover the play buttons */
  .sounds { list-style: none; margin: 0; padding: 0 10px 0 0; max-height: 180px; overflow-y: auto; scrollbar-width: thin; scrollbar-gutter: stable; display: flex; flex-direction: column; gap: 2px; }
  .sounds li { display: flex; align-items: center; border-radius: 6px; }
  .sounds li.on { background: var(--card); color: var(--lime); }
  .opt { flex: 1; text-align: left; background: none; color: inherit; border: 0; padding: 4px 6px; font: inherit; font-size: 12px; cursor: pointer; }
  .opt:hover { color: var(--lime); }
  .play { background: none; color: var(--muted); border: 0; padding: 4px 6px; cursor: pointer; }
  /* range: thin track filled up to the value, round thumb */
  input[type="range"] { appearance: none; width: 100%; height: 16px; margin: 0; background: none; cursor: pointer; }
  input[type="range"]::-webkit-slider-runnable-track { height: 4px; border-radius: 2px; background: linear-gradient(to right, var(--lime) var(--p), #333 var(--p)); }
  input[type="range"]::-webkit-slider-thumb { appearance: none; width: 14px; height: 14px; margin-top: -5px; border-radius: 50%; background: var(--text); border: 2px solid var(--lime); }
  /* switch for booleans */
  .switch { appearance: none; width: 30px; height: 17px; margin: 0; border-radius: 999px; background: #333; position: relative; cursor: pointer; transition: background 150ms ease-out; flex: none; }
  .switch::after { content: ""; position: absolute; top: 2px; left: 2px; width: 13px; height: 13px; border-radius: 50%; background: var(--text); transition: transform 150ms ease-out; }
  .switch:checked { background: var(--lime); }
  .switch:checked::after { transform: translateX(13px); background: #111; }
  input[type="color"] { width: 36px; height: 22px; padding: 0; border: 0; background: none; cursor: pointer; }
  .edit { display: inline-flex; align-items: center; gap: 6px; align-self: flex-start; background: var(--card); color: var(--text); border: 0; border-radius: 8px; padding: 4px 10px; font: inherit; cursor: pointer; }
  .edit:hover { color: var(--lime); }
  @media (prefers-reduced-motion: reduce) { .switch, .switch::after { transition: none; } }
</style>
