<script lang="ts">
  // Web terminal (remote.terminal): tabs are tmux sessions on the PC (`term_list`), each shown by xterm.js over
  // `/api/term`. Only the open tab is connected; switching re-attaches and tmux redraws its screen.
  import { Terminal } from "@xterm/xterm";
  import { FitAddon } from "@xterm/addon-fit";
  import "@xterm/xterm/css/xterm.css";
  import { onMount, untrack } from "svelte";
  import Icon from "./Icon.svelte";
  import { backoff, invoke } from "./transport";
  import { ui } from "./ui.svelte";
  let { id = null, full = false, fail, close }: { id?: string | null; full?: boolean; fail: (e: unknown) => void; close: () => void } = $props();
  let tabs = $state<string[]>([]);
  let active = $state("");
  let big = $state(false);
  let ctrl = $state(false); // phone key bar: the next key is sent with Ctrl
  let send: (d: string) => void = () => {};
  let picked: () => string = () => "";
  let copied = $state(false);
  // The selection if there is one (Shift+drag: tmux takes plain drags), else the tab's history from tmux.
  // The text goes in as a promise so Safari still counts the click as the gesture once tmux answers.
  async function copy() {
    const sel = picked();
    const text = sel ? Promise.resolve(sel) : invoke<string>("term_copy", { name: active });
    try {
      await navigator.clipboard.write([new ClipboardItem({ "text/plain": text.then((t) => new Blob([t], { type: "text/plain" })) })]);
    } catch {
      await navigator.clipboard.writeText(await text).catch(fail);
    }
    copied = true;
    setTimeout(() => (copied = false), 1200);
  }

  const fresh = () => { let n = 1; while (tabs.includes(`${n}`)) n++; return `${n}`; };
  const add = () => { const t = fresh(); tabs.push(t); active = t; };
  const shut = (t: string) => {
    invoke("term_close", { name: t }).catch(() => {}); // a tab whose shell already exited has no session left
    tabs = tabs.filter((x) => x !== t);
    if (active === t) active = tabs.at(-1) ?? "";
    if (!tabs.length) close();
  };
  let loaded = $state(false);
  onMount(() => {
    invoke<string[]>("term_list").then((l) => {
      tabs = l.sort((a, b) => +a - +b || a.localeCompare(b));
      if (!tabs.length && !ui.term.req) add();
      else if (!ui.term.req) active = tabs[0]; // with a Run pending, only its new tab connects
      loaded = true;
    }, fail);
  });
  // Run / Play opens a new tab: never types into a shell that may be busy.
  $effect(() => {
    const r = ui.term.req;
    if (loaded && r && !r.tab) untrack(() => (add(), (r.tab = active)));
  });

  function pane(el: HTMLElement, name: string) {
    const term = new Terminal({ fontFamily: '"JetBrains Mono", ui-monospace, monospace', fontSize: 13, cursorBlink: true, theme: { background: "#0b0b0b" } });
    const fit = new FitAddon();
    term.loadAddon(fit);
    term.open(el);
    picked = () => term.getSelection();
    // Ctrl+Shift+C copies the selection (Ctrl+C stays the shell's interrupt).
    // Esc belongs to the shell (vim, Claude Code): only a second one within half a second leaves the terminal, and is not sent.
    let esc = 0;
    term.attachCustomKeyEventHandler((e) => {
      if (e.type === "keydown" && !e.repeat) {
        const twice = e.key === "Escape" && e.timeStamp - esc < 500;
        esc = e.key === "Escape" && !twice ? e.timeStamp : -1000;
        if (twice) return term.blur(), false;
      }
      return !(e.type === "keydown" && e.ctrlKey && e.shiftKey && e.code === "KeyC" && (e.preventDefault(), copy(), true));
    });
    fit.fit();
    const enc = new TextEncoder();
    let ws: WebSocket | null = null, gone = false, tries = 0;
    const sid = ui.term.req?.id ?? id; // a new tab starts in the folder of the session it was opened from
    send = (d: string) => {
      if (ctrl && d.length === 1 && /[a-z@\[\\\]^_]/i.test(d)) (d = String.fromCharCode(d.toUpperCase().charCodeAt(0) & 31)), (ctrl = false);
      if (ws?.readyState === WebSocket.OPEN) ws.send(enc.encode(d));
    };
    const connect = () => {
      const q = new URLSearchParams({ name, cols: `${term.cols}`, rows: `${term.rows}`, ...(sid ? { id: sid } : {}) });
      ws = new WebSocket(`${location.protocol === "https:" ? "wss" : "ws"}://${location.host}/api/term?${q}`);
      ws.binaryType = "arraybuffer";
      ws.onopen = () => {
        tries = 0;
        const r = ui.term.req;
        if (r?.tab === name) (ui.term.req = null), send(r.cmd + (r.go ? "\r" : "")); // typed into its new shell; Play also runs it
        term.focus();
      };
      ws.onmessage = (m) => term.write(typeof m.data === "string" ? m.data : new Uint8Array(m.data));
      ws.onclose = (e) => {
        if (gone) return;
        if (e.code === 1000 || e.code === 1005) return shut(name); // `exit` in the shell: the tab is done
        term.write("\r\n\x1b[2m[connection lost, reconnecting…]\x1b[0m\r\n");
        setTimeout(() => !gone && connect(), backoff(tries++));
      };
    };
    connect();
    term.onData(send);
    term.onBinary((d) => ws?.readyState === WebSocket.OPEN && ws.send(Uint8Array.from(d, (c) => c.charCodeAt(0))));
    const ro = new ResizeObserver(() => {
      fit.fit();
      if (ws?.readyState === WebSocket.OPEN) ws.send(JSON.stringify({ cols: term.cols, rows: term.rows }));
    });
    ro.observe(el);
    return () => ((gone = true), ro.disconnect(), ws?.close(), term.dispose());
  }
  const KEYS: [string, string][] = [["Esc", "\x1b"], ["Tab", "\t"], ["↑", "\x1b[A"], ["↓", "\x1b[B"], ["←", "\x1b[D"], ["→", "\x1b[C"], ["^C", "\x03"], ["^D", "\x04"]];
</script>

<div class="tpanel" class:full class:big>
  <div class="tabs">
    {#each tabs as t (t)}
      <span class="tab" class:on={t === active}>
        <button onclick={() => (active = t)}>shell {t}</button>
        <button class="x" title="Close this shell" aria-label="Close shell {t}" onclick={() => shut(t)}><Icon name="x-mark" size={12} /></button>
      </span>
    {/each}
    <button title="New shell" aria-label="New shell" onclick={add}><Icon name="plus" size={14} /></button>
    <span class="sp"></span>
    {#if active}<button title="Copy the selection, or the whole shell output if nothing is selected (Shift+drag to select)" aria-label="Copy output" onclick={copy}><Icon name={copied ? "check" : "clipboard-document"} size={14} /></button>{/if}
    {#if !full}<button title={big ? "Restore" : "Maximize"} aria-label={big ? "Restore" : "Maximize"} onclick={() => (big = !big)}><Icon name={big ? "chevron-down" : "chevron-up"} size={14} /></button>{/if}
    <button title="Hide the terminal (shells keep running)" aria-label="Hide the terminal" onclick={close}><Icon name="x-mark" size={14} /></button>
  </div>
  {#key active}{#if active}<div class="screen" {@attach (el) => untrack(() => pane(el, active))}></div>{/if}{/key}
  {#if full}
    <div class="keys">
      <button class:on={ctrl} onclick={() => (ctrl = !ctrl)}>Ctrl</button>
      {#each KEYS as [label, seq]}<button onclick={() => send(seq)}>{label}</button>{/each}
    </div>
  {/if}
</div>

<style>
  .tpanel { display: flex; flex-direction: column; height: 40vh; min-height: 160px; border-top: 1px solid var(--line); background: #0b0b0b; }
  .tpanel.big { height: 85vh; }
  .tpanel.full { flex: 1; height: auto; min-height: 0; border: 0; }
  .tabs { display: flex; align-items: center; gap: 2px; padding: 0 6px; background: var(--well); font-size: 12px; overflow-x: auto; }
  .tabs button { background: none; border: 0; color: var(--muted); font: inherit; padding: 6px 8px; min-height: 0 !important; cursor: pointer; display: inline-flex; align-items: center; }
  .tab { display: inline-flex; align-items: center; border-bottom: 2px solid transparent; }
  .tab.on { border-bottom-color: var(--lime); }
  .tab.on button { color: var(--text); }
  .tab .x { padding: 6px 4px; }
  .sp { flex: 1; }
  .screen { flex: 1; min-height: 0; padding: 4px 0 0 6px; }
  .keys { display: flex; gap: 4px; padding: 6px; background: var(--well); overflow-x: auto; }
  .keys button { flex: none; background: var(--btn); color: var(--text); border: 0; border-radius: 6px; padding: 0 12px; font: 12px "JetBrains Mono", monospace; }
  .keys button.on { background: var(--lime); color: var(--on-lime); }
</style>
