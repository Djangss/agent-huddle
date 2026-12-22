// Both options are written by huddled (kwinrc, [Script-agent-huddle-gamemode]), which then loads this script again.
const gameMode = readConfig("gameMode", true);
const onTop = readConfig("onTop", true);

// Keep the widget above other windows. Matched by app id: the installed web app has the same title.
function top(w) { if (w.resourceClass === "huddled") w.keepAbove = onTop; }
workspace.windowList().forEach(top);
workspace.windowAdded.connect(top); // showing a hidden widget makes a new window

// Minimize Agent Huddle while the active window is fullscreen (games); restore only what we minimized.
let hiddenByUs = false;
function huddles() { return workspace.windowList().filter(w => w.caption === "Agent Huddle"); }
function update() {
    const a = workspace.activeWindow;
    const game = !!a && a.fullScreen && a.caption !== "Agent Huddle";
    if (game && !hiddenByUs) {
        for (const h of huddles()) if (!h.minimized) { h.minimized = true; hiddenByUs = true; }
    } else if (!game && hiddenByUs) {
        for (const h of huddles()) h.minimized = false;
        hiddenByUs = false;
    }
}
function watch(w) { w.fullScreenChanged.connect(update); }
if (gameMode) {
    workspace.windowList().forEach(watch);
    workspace.windowAdded.connect(w => { watch(w); update(); });
    workspace.windowActivated.connect(update);
    update();
}
