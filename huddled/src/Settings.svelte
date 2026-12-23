<script lang="ts">
  import { invoke, listen, web } from "./transport";
  import { device, KINDS, paint, setDevice } from "./device";
  import { pushable, pushOn, resendPush, setPush } from "./push";
  import { onMount } from "svelte";
  import Icon from "./Icon.svelte";
  type S = { size: string; width: number; height: number; scale: number; sound: boolean; sound_volume: number; permission_timeout_secs: number; question_timeout_secs: number; auto_summary: boolean; dictation: boolean; dictation_language: string; dictation_languages: string[]; game_mode: boolean; always_on_top: boolean; accent: string; sound_attention: string | null; sound_done: string | null };
  let { fail }: { fail: (e: unknown) => void } = $props();
  let s = $state<S | null>(null);
  // The daemon re-sends the whole config after every write, so the tray, Ctrl+= and edge drags show up here too.
  onMount(() => {
    if (web) return void (pushable && pushOn().then((v) => (notif = v)));
    invoke<S>("get_settings").then((v) => (s = v));
    const un = listen<S>("config", (e) => (s = e.payload));
    return () => void un.then((f) => f());
  });
  const set = (key: string, value: unknown) => invoke("set_setting", { key, value: String(value) }).catch(fail);
  // The web page: this device's own settings, nothing of the PC's.
  let dev = $state({ ...device });
  let accent = $state(web ? paint() : "");
  let notif = $state(false);
  const touch = web && matchMedia("(pointer: coarse)").matches; // a computer's browser has its own zoom, and ignores text-size-adjust
  const save = (p: Partial<typeof device>) => { accent = setDevice(p); dev = { ...device }; };
  const togglePush = (el: HTMLInputElement) => setPush(el.checked).catch((e) => (fail(e), pushOn())).then((v) => (el.checked = notif = v));
  const kind = (k: string, on: boolean) => { save({ push: KINDS.map((x) => x[0]).filter((x) => (x === k ? on : dev.push.includes(x))) }); resendPush().catch(fail); };
  let sounds = $state<[string, string][]>([]);
  let open = $state<"" | "attention" | "done" | "language">("");
  const pick = (which: "attention" | "done", path: string | null) => { open = ""; invoke("set_sound", { attention: which === "attention", path }).catch(fail); };
  const toggleList = (which: "attention" | "done") => {
    open = open === which ? "" : which;
    if (open) invoke<[string, string][]>("list_sounds").then((v) => (sounds = v)).catch(fail);
  };
  const sizes = ["compact", "wide", "big", "huge", "custom"];
</script>

{#if web}
  <div class="settings">
    <p class="note">For this device only.</p>
    {#if pushable}
      {@render toggle("Notifications", notif, togglePush)}
      {#if notif}
        <div class="item box kinds">
          {#each KINDS as [k, name] (k)}<label class="kind"><span>{name}</span><input type="checkbox" class="switch" checked={dev.push.includes(k)} onchange={(e) => kind(k, e.currentTarget.checked)} /></label>{/each}
        </div>
      {/if}
    {:else}
      <p class="item box note">Notifications need the app on the Home Screen.</p>
    {/if}
    {#if touch}{@render slider("Text size", dev.text, 85, 150, 5, `${dev.text} %`, (v) => save({ text: Number(v) }))}{/if}
    <div class="item box row"><span class="name">Accent color</span>
      <span class="own">{#if dev.accent}<button class="btn" onclick={() => save({ accent: "" })}>Same as PC</button>{/if}<input type="color" aria-label="Accent color" value={accent} onchange={(e) => save({ accent: e.currentTarget.value })} /></span>
    </div>
  </div>
{:else if s}
  <div class="settings">
    <div class="item box">
      <span class="name">Size</span>
      <div class="seg">{#each sizes as z}<button class="btn" class:primary={s.size === z} aria-pressed={s.size === z} onclick={() => set("size", z)}>{z[0].toUpperCase() + z.slice(1)}</button>{/each}</div>
      {#if s.size === "custom"}
        <div class="dims">
          <label>W <input class="field" type="number" min="240" max="2000" value={Math.round(s.width)} onchange={(e) => set("width", e.currentTarget.value)} /></label>
          <label>H <input class="field" type="number" min="160" max="3000" value={Math.round(s.height)} onchange={(e) => set("height", e.currentTarget.value)} /></label>
          <span class="unit">px</span>
        </div>
      {/if}
    </div>
    {@render slider("Scale", s.scale, 0.75, 1.5, 0.05, `${Math.round(s.scale * 100)} %`, (v) => set("scale", v))}
    {@render toggle("Sound", s.sound, (el) => set("sound", el.checked))}
    {@render slider("Volume", s.sound_volume, 0, 1, 0.05, `${Math.round(s.sound_volume * 100)} %`, (v) => set("sound_volume", v))}
    {@render soundRow("Attention sound", "attention", s.sound_attention)}
    {@render soundRow("Done sound", "done", s.sound_done)}
    {@render secs("Permission wait", "permission_timeout_secs", s.permission_timeout_secs)}
    {@render secs("Question wait", "question_timeout_secs", s.question_timeout_secs)}
    <div class="item box">
      <label class="head"><span class="name">Dictation</span><input type="checkbox" class="switch" checked={s.dictation} onchange={(e) => set("dictation", e.currentTarget.checked)} /></label>
      <p class="note">A microphone in the reply box, here and on the web page. Your voice is sent to Anthropic. Needs tmux and Claude Code signed in to a claude.ai account.</p>
      {#if s.dictation}
        <span class="head"><span class="name">Language</span>
          <button class="btn pick" aria-expanded={open === "language"} onclick={() => (open = open === "language" ? "" : "language")}>{s.dictation_language} <Icon name="chevron-down" size={12} /></button>
        </span>
        {#if open === "language"}
          <ul class="sounds">
            {#each s.dictation_languages as l (l)}<li class:on={l === s.dictation_language}><button class="opt" onclick={() => { open = ""; set("dictation_language", l); }}>{l}</button></li>{/each}
          </ul>
        {/if}
      {/if}
    </div>
    {@render toggle("Auto summary", s.auto_summary, (el) => set("auto_summary", el.checked))}
    {@render toggle("Always on top", s.always_on_top, (el) => set("always_on_top", el.checked))}
    {@render toggle("Game mode", s.game_mode, (el) => set("game_mode", el.checked))}
    <label class="item box row"><span class="name">Accent color</span><input type="color" value={s.accent} onchange={(e) => set("accent", e.currentTarget.value)} /></label>
    <button class="btn edit" onclick={() => invoke("open_config").catch(fail)}><Icon name="pencil-square" size={14} /> Edit config file</button>
  </div>
{/if}

{#snippet slider(name: string, v: number, min: number, max: number, step: number, shown: string, put: (v: string) => void)}
  <label class="item box">
    <span class="head"><span class="name">{name}</span><span class="val">{shown}</span></span>
    <input type="range" {min} {max} {step} value={v} style:--p="{((v - min) / (max - min)) * 100}%" onchange={(e) => put(e.currentTarget.value)} />
  </label>
{/snippet}

{#snippet soundRow(name: string, which: "attention" | "done", cur: string | null)}
  <div class="item box">
    <span class="head"><span class="name">{name}</span>
      <button class="btn pick" onclick={() => toggleList(which)}>{cur ? (sounds.find((x) => x[1] === cur)?.[0] ?? cur.split("/").pop()?.replace(/\.[^.]+$/, "")) : "Default (thock)"} <Icon name="chevron-down" size={12} /></button>
    </span>
    {#if open === which}
      <ul class="sounds">
        <li class:on={!cur}><button class="opt" onclick={() => pick(which, null)}>Default (thock)</button></li>
        {#each sounds as [n, p]}
          <li class:on={p === cur}>
            <button class="opt" onclick={() => pick(which, p)}>{n}</button>
            <button class="ghost" aria-label="Play {n}" onclick={() => invoke("preview_sound", { path: p }).catch(fail)}><Icon name="play" size={12} /></button>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
{/snippet}

{#snippet secs(name: string, key: string, v: number)}
  <label class="item box row"><span class="name">{name}</span><span class="num"><input class="field" type="number" min="5" max="86400" value={Math.round(v)} onchange={(e) => set(key, e.currentTarget.value)} /> s</span></label>
{/snippet}

{#snippet toggle(name: string, on: boolean, put: (el: HTMLInputElement) => void)}
  <label class="item box row"><span class="name">{name}</span><input type="checkbox" class="switch" checked={on} onchange={(e) => put(e.currentTarget)} /></label>
{/snippet}

<style>
  .settings { display: flex; flex-direction: column; gap: 6px; padding: 0 12px 8px; min-height: 0; overflow-y: auto; scrollbar-width: thin; }
  .note { margin: 0; color: var(--muted); font-size: 12px; }
  .own { display: flex; align-items: center; gap: 8px; }
  .kinds { gap: 0; }
  .kind { display: flex; align-items: center; justify-content: space-between; min-height: 36px; }
  .item { display: flex; flex-direction: column; gap: 6px; }
  .item.row { flex-direction: row; align-items: center; justify-content: space-between; }
  .head { display: flex; justify-content: space-between; align-items: baseline; }
  .val { color: var(--muted); font-size: 12px; font-variant-numeric: tabular-nums; }
  /* size: a group of buttons instead of a native <select> (unreadable with some GTK themes) */
  .seg { display: flex; flex-wrap: wrap; gap: 4px; }
  .seg button { flex: 1; padding-inline: 8px; }
  .dims { display: flex; align-items: center; gap: 8px; color: var(--muted); font-size: 12px; }
  .dims label { display: flex; align-items: center; gap: 4px; }
  .dims input, .num input { width: 64px; appearance: textfield; }
  .dims input::-webkit-inner-spin-button, .num input::-webkit-inner-spin-button { appearance: none; }
  .num { display: flex; align-items: center; gap: 4px; color: var(--muted); font-size: 12px; }
  .pick { flex: 0 1 auto; max-width: 60%; overflow: hidden; }
  /* gutter + right padding: the (overlay) scrollbar must not cover the play buttons */
  .sounds { list-style: none; margin: 0; padding: 0 10px 0 0; max-height: 180px; overflow-y: auto; scrollbar-width: thin; scrollbar-gutter: stable; display: flex; flex-direction: column; gap: 2px; }
  .sounds li { display: flex; align-items: center; border-radius: 6px; }
  .sounds li.on { background: var(--lift); color: var(--lime-text); }
  .opt { flex: 1; text-align: left; background: none; color: inherit; border: 0; padding: 4px 6px; font: inherit; font-size: 12px; cursor: pointer; }
  .opt:hover { color: var(--lime-text); }
  /* range: thin track filled up to the value, round thumb */
  input[type="range"] { appearance: none; width: 100%; height: 16px; margin: 0; background: none; cursor: pointer; }
  input[type="range"]::-webkit-slider-runnable-track { height: 4px; border-radius: 2px; background: linear-gradient(to right, var(--lime) var(--p), var(--btn) var(--p)); }
  input[type="range"]::-webkit-slider-thumb { appearance: none; width: 14px; height: 14px; margin-top: -5px; border-radius: 50%; background: var(--text); border: 2px solid var(--lime); }
  input[type="range"]::-moz-range-track { height: 4px; border-radius: 2px; background: linear-gradient(to right, var(--lime) var(--p), var(--btn) var(--p)); }
  input[type="range"]::-moz-range-thumb { width: 10px; height: 10px; border-radius: 50%; background: var(--text); border: 2px solid var(--lime); }
  /* switch for booleans */
  .switch { appearance: none; width: 30px; height: 17px; margin: 0; border-radius: 999px; background: var(--btn); position: relative; cursor: pointer; transition: background 150ms ease-out; flex: none; }
  .switch::after { content: ""; position: absolute; top: 2px; left: 2px; width: 13px; height: 13px; border-radius: 50%; background: var(--text); transition: transform 150ms ease-out; }
  .switch:checked { background: var(--lime); }
  .switch:checked::after { transform: translateX(13px); background: var(--on-lime); }
  input[type="color"] { width: 36px; height: 22px; padding: 0; border: 0; background: none; cursor: pointer; }
  .edit { align-self: flex-start; }
  @media (prefers-reduced-motion: reduce) { .switch, .switch::after { transition: none; } }
</style>
