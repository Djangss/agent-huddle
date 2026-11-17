BIN ?= $(HOME)/.local/bin
SETTINGS ?= $(HOME)/.claude/settings.json
UNIT_DIR ?= $(HOME)/.config/systemd/user

.PHONY: build test install uninstall
build:
	cargo build --release -p huddle-hook -p huddle-core
	cd huddled && pnpm install --frozen-lockfile && pnpm tauri build --no-bundle

test:
	cargo test --workspace --exclude huddled
	scripts/test-install-hooks
	cd huddled && pnpm check && pnpm build

install: build
	install -Dm755 target/release/huddle-hook target/release/huddled target/release/huddle-sim -t $(BIN)
	install -Dm644 systemd/huddled.service -t $(UNIT_DIR)
	# Wayland takes the window icon from the .desktop file matching the app id (huddled)
	install -Dm644 desktop/huddled.desktop -t $(HOME)/.local/share/applications
	install -Dm644 huddled/src-tauri/icons/icon.svg $(HOME)/.local/share/icons/hicolor/scalable/apps/huddled.svg
	scripts/install-hooks install $(SETTINGS) $(BIN)/huddle-hook
	@echo "Enable the widget: systemctl --user daemon-reload && systemctl --user enable --now huddled"

uninstall:
	rm -f $(HOME)/.local/share/applications/huddled.desktop $(HOME)/.local/share/icons/hicolor/scalable/apps/huddled.svg
	scripts/install-hooks uninstall $(SETTINGS)
	-systemctl --user disable --now huddled
	rm -f $(BIN)/huddle-hook $(BIN)/huddled $(BIN)/huddle-sim $(UNIT_DIR)/huddled.service
