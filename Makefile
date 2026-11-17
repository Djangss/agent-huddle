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
	scripts/install-hooks install $(SETTINGS) $(BIN)/huddle-hook
	@echo "Enable the widget: systemctl --user daemon-reload && systemctl --user enable --now huddled"

uninstall:
	scripts/install-hooks uninstall $(SETTINGS)
	-systemctl --user disable --now huddled
	rm -f $(BIN)/huddle-hook $(BIN)/huddled $(BIN)/huddle-sim $(UNIT_DIR)/huddled.service
