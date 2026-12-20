# pumpface — a status display for the LCD on a CPU cooler's pump.
#
#   make test        formatting, clippy with warnings as errors, then the tests
#   make preview     draw layouts/quantum.yaml with made-up readings to preview.png
#                    (LAYOUT=<file> and THEME=<name> choose others)
#   make designer    open the designer (LAYOUT=<file> chooses another layout than the active one)
#   make fuzz        feed every input with broken data (TIME=<seconds>, TARGETS="<names>")
#   make audit       known security holes, licences and origin of every library; needs cargo-deny
#   make deb         build dist/pumpface_<VERSION>_amd64.deb for this Ubuntu release; needs nfpm
#   make install-designer, make uninstall-designer
#                    put the designer in your own application menu, or take it out; no sudo

SHELL  := /bin/bash
LAYOUT ?= layouts/quantum.yaml
THEME  ?=

# Only for the user who runs it; the package will install it for everyone.
PREFIX ?= $(HOME)/.local
ICON   := $(PREFIX)/share/icons/hicolor/scalable/apps/pumpface.svg
ENTRY  := $(PREFIX)/share/applications/net.lemche.pumpface.desktop

.PHONY: help test fuzz audit deb preview designer install-designer uninstall-designer
.DEFAULT_GOAL := help

help:
	@sed -n '3,11s/^#   //p' Makefile

test:
	cargo fmt --check
	cargo clippy --locked --workspace --all-targets -- -D warnings
	cargo test --locked --workspace
	@if command -v shellcheck > /dev/null; then shellcheck -S warning tools/*.sh packaging/pumpface-setup packaging/scripts/*.sh && echo "shellcheck clean"; \
	 else echo "shellcheck not installed: sudo apt install shellcheck"; fi

fuzz:
	tools/fuzz.sh $(or $(TIME),60) $(TARGETS)

audit:
	cargo deny --locked check

deb:
	tools/build-deb.sh

preview:
	cargo run --locked --release -p pumpface-render --example preview -- $(LAYOUT) preview.png $(THEME)

designer:
	cargo run --locked --release -p pumpface-designer -- $(if $(filter command line environment,$(origin LAYOUT)),$(LAYOUT))

install-designer:
	cargo build --locked --release -p pumpface-designer
	install -D -m 0755 target/release/pumpface-designer "$(PREFIX)/bin/pumpface-designer"
	install -D -m 0644 branding/svg/pumpface-app-icon.svg "$(ICON)"
	install -D -m 0644 packaging/net.lemche.pumpface.desktop "$(ENTRY)"

uninstall-designer:
	rm -f "$(PREFIX)/bin/pumpface-designer" "$(ICON)" "$(ENTRY)"
