BIN ?= $(HOME)/.local/bin
SETTINGS ?= $(HOME)/.claude/settings.json
# Codex hooks, installed only when the codex command exists
CODEX_HOOKS ?= $(or $(CODEX_HOME),$(HOME)/.codex)/hooks.json
# STATUSLINE=no leaves your status line alone (model/context then come from the transcript; no usage bar)
STATUSLINE ?= yes
KWIN_DIR ?= $(HOME)/.local/share/kwin/scripts
UNIT_DIR ?= $(HOME)/.config/systemd/user

.PHONY: build test install uninstall
build:
	cargo build --release -p huddle-hook -p huddle-core
	cd huddled && pnpm install --frozen-lockfile && pnpm tauri build --no-bundle

test:
	cargo test --workspace --exclude huddled
	scripts/test-install-hooks
	cd huddled && node --experimental-strip-types --test src/*.test.ts && pnpm check && pnpm build

install: build
	install -Dm755 target/release/huddle-hook target/release/huddled target/release/huddle-sim -t $(BIN)
	install -Dm644 systemd/huddled.service -t $(UNIT_DIR)
	# Wayland takes the window icon from the .desktop file matching the app id (huddled)
	install -Dm644 desktop/huddled.desktop -t $(HOME)/.local/share/applications
	install -Dm644 desktop/sounds/thock.oga -t "$${XDG_DATA_HOME:-$(HOME)/.local/share}/agent-huddle/sounds" # default attention and done sound
	install -Dm644 huddled/src-tauri/icons/icon.svg $(HOME)/.local/share/icons/hicolor/scalable/apps/huddled.svg
	scripts/install-hooks install $(SETTINGS) $(BIN)/huddle-hook $(if $(filter no,$(STATUSLINE)),--no-statusline)
	@if command -v codex >/dev/null; then scripts/install-hooks install $(CODEX_HOOKS) $(BIN)/huddle-hook --codex && echo "Codex hooks installed: choose Trust all and continue when codex asks"; fi
	# KDE only: keeps the widget on top, and minimizes it while a fullscreen window is active (game mode). Skipped without KDE tools: the widget runs without it.
	@if command -v kwriteconfig6 >/dev/null && command -v qdbus6 >/dev/null; then \
		mkdir -p $(KWIN_DIR) && rm -rf $(KWIN_DIR)/agent-huddle-gamemode && cp -r kwin/agent-huddle-gamemode $(KWIN_DIR)/ && \
		kwriteconfig6 --file kwinrc --group Plugins --key agent-huddle-gamemodeEnabled true && \
		{ qdbus6 org.kde.KWin /KWin reconfigure || true; }; \
	else echo "KDE tools not found: skipping the KWin script"; fi
	# A running old daemon must not receive the new events (StatusLine): restart it if it runs.
	-systemctl --user daemon-reload && systemctl --user try-restart huddled
	@echo "Enable the widget: systemctl --user enable --now huddled"

uninstall:
	rm -f "$${XDG_DATA_HOME:-$(HOME)/.local/share}/agent-huddle/sounds/thock.oga" $(HOME)/.local/share/applications/huddled.desktop $(HOME)/.local/share/icons/hicolor/scalable/apps/huddled.svg
	scripts/install-hooks uninstall $(SETTINGS)
	@if [ -f $(CODEX_HOOKS) ]; then scripts/install-hooks uninstall $(CODEX_HOOKS) --codex; fi
	@if command -v kwriteconfig6 >/dev/null && command -v qdbus6 >/dev/null; then \
		kwriteconfig6 --file kwinrc --group Plugins --key agent-huddle-gamemodeEnabled false; \
		rm -rf $(KWIN_DIR)/agent-huddle-gamemode; \
		qdbus6 org.kde.KWin /KWin reconfigure || true; \
	fi
	-systemctl --user disable --now huddled
	rm -f $(BIN)/huddle-hook $(BIN)/huddled $(BIN)/huddle-sim $(UNIT_DIR)/huddled.service
