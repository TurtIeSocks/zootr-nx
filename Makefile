# Every build, test, generator and CI step in the repo, one target each.
# `make` or `make help` lists them. Targets that read the game need the
# dump in `dump/` (CONTRIBUTING.md); without it those tests skip and pass.
#
# Pass arguments with ARGS, and a target's own settings by name:
#   make live ARGS="--grep Rupee"
#   make derive AREAS="deku-tree fire-temple"

.DEFAULT_GOAL := help
SHELL := bash

ZOOTR := target/debug/zootr
# The CLI from source, built as it runs.
RUN := cargo run -q -p zootr-cli --
# CI's cargo test: unit and integration tests, never the slow doctests.
TEST := cargo test --workspace --lib --bins --tests
CI_CONFIG := --config .github/cargo-ci.toml
CLIPPY_DENY := -D warnings -D clippy::self_named_module_files
# The hook's unicorn tests (GPL, never in a release), Linux CI only.
EMU := --features zootr-patch/emu
LOGIC_TESTS := rules:: logic:: tools::
# An Archipelago checkout with its .venv, for the world's Python tests.
ARCHIPELAGO ?= $(ZOOTR_ARCHIPELAGO)
# `make debug`'s port, shared by Vite and Tauri's devUrl. Left empty, it
# takes the first free port from 1620 up.
DEV_PORT ?=

.PHONY: help
help: ## List every target
	@awk 'BEGIN {FS = ":.*## "} \
		/^##@/ {printf "\n\033[1m%s\033[0m\n", substr($$0, 5)} \
		/^[a-z][a-z0-9-]*:.*## / {printf "  \033[36m%-18s\033[0m %s\n", $$1, $$2} \
		/^#  [a-z]/ {printf "  %s\n", substr($$0, 4)}' $(MAKEFILE_LIST)

##@ Build and run

# `zootr live` reads the running game's memory, which macOS only allows a
# binary signed with the debugger entitlement. Signing redoes every build.
.PHONY: zootr live play-server debug release open cli-release
zootr: ## Build the CLI and sign it for live reads
	cargo build -p zootr-cli
	codesign -f -s - --entitlements crates/zootr-cli/live.entitlements $(ZOOTR)

live: zootr ## Print game values as they change (ARGS="--grep Rupee")
	$(ZOOTR) live $(ARGS)

play-server: ## Build the server agents play through, signed for live reads
	cargo build --release -p zootr-mcp
	$(if $(filter Darwin,$(shell uname -s)),codesign -f -s - --entitlements crates/zootr-cli/live.entitlements target/release/zootr-mcp)

debug: ## Run the app in dev mode, signed for live reads (DEV_PORT=1700, or the first free)
	@port=$(DEV_PORT); \
	if [ -z "$$port" ]; then \
		port=1620; \
		while lsof -iTCP:$$port -sTCP:LISTEN -t >/dev/null 2>&1; do port=$$((port + 1)); done; \
	fi; \
	echo "zootr-app: dev server on port $$port"; \
	cd app && pnpm install && ZOOTR_DEV_PORT=$$port pnpm tauri dev \
		--config "{\"build\":{\"devUrl\":\"http://localhost:$$port\"}}"

release: ## Bundle the app locally, without the updater's artifacts
	cd app && pnpm install && pnpm tauri build --bundles app --config '{"bundle":{"createUpdaterArtifacts":false}}'

# What `make release` built: the bundle on macOS, the bare binary elsewhere.
ifeq ($(OS),Windows_NT)
APP := target/release/zootr-app.exe
else ifeq ($(shell uname -s),Darwin)
APP := target/release/bundle/macos/zootr-nx.app
OPEN := open
else
APP := target/release/zootr-app
endif

open: ## Open the app `make release` built
	@test -e $(APP) || { echo "$(APP) is missing: run make release first"; exit 1; }
	$(OPEN) $(APP) >/dev/null 2>&1 &

cli-release: ## Build the release CLI as release.yml does, signed for live reads
	cargo build --release -p zootr-cli -p zootr-app --bin zootr --no-default-features
	codesign -f -s - --entitlements crates/zootr-cli/live.entitlements target/release/zootr

##@ Check (what CI's Rust, App and File size jobs run)

.PHONY: ci fmt fmt-check clippy clippy-emu clippy-release test test-emu test-logic test-live app-install typecheck lint test-app app file-size pins example doc-check
ci: fmt-check clippy clippy-release test example doc-check app file-size ## Every PR check that runs without the dump or Archipelago

fmt: ## Format the Rust code
	cargo fmt

fmt-check: ## Check the Rust formatting, as CI does
	cargo fmt --check

clippy: ## Clippy with CI's denials
	cargo clippy --all-targets -- $(CLIPPY_DENY)

clippy-emu: ## Clippy with the hook's unicorn tests, as CI's Linux job does
	cargo clippy --all-targets $(EMU) -- $(CLIPPY_DENY)

clippy-release: ## Clippy on the app and the CLI as a release has them, with no developer commands
	cargo clippy -p zootr-cli -p zootr-app --all-targets --no-default-features -- $(CLIPPY_DENY)

test: ## Every Rust test, with CI's settings
	$(TEST) $(CI_CONFIG)

test-emu: ## Every Rust test with the hook's unicorn tests, as CI's Linux job does
	$(TEST) $(EMU) $(CI_CONFIG)

# The workspace's build folder, versions and settings, so that only our own
# crates build again.
OUTSIDE := cd examples/outside && OOT_DUMP= cargo
OUTSIDE_AS := --target-dir ../../target --config ../../.github/cargo-ci.toml \
	--config 'profile.dev.package."*".opt-level=3'
example: ## Build examples/outside and the examples in oot-api's docs, with no dump
	cp Cargo.lock examples/outside/
	$(OUTSIDE) build --bins $(OUTSIDE_AS)
	$(OUTSIDE) run $(OUTSIDE_AS)
	$(OUTSIDE) run --bin checks $(OUTSIDE_AS)
	OOT_DUMP= cargo test -p oot-api --doc $(CI_CONFIG)

# The crates whose docs oot-api's show.
LIBRARY := $(addprefix -p ,oot-api oot-dump zootr-game zootr-raw zootr-hook \
	ounce-formats ounce-romfs nup-format)
doc-check: ## Build the library's docs with no dump, a broken link failing it
	OOT_DUMP= RUSTDOCFLAGS="-D warnings" cargo doc --no-deps $(LIBRARY) $(CI_CONFIG)

test-logic: ## The logic tests alone: a change to logic data or rules (about 3 s)
	cargo test -p zootr-logic --lib -- $(LOGIC_TESTS)

test-live: ## The live crate's tests: around, derive, nav, play, sweep and the rest
	cargo test -p zootr-derive -p zootr-live --lib

app-install: ## Install the app's packages from the lockfile
	cd app && pnpm install --frozen-lockfile

typecheck: ## Type check the app
	cd app && pnpm typecheck

lint: ## Lint and format check the app (Biome)
	cd app && pnpm lint

test-app: ## The app's tests (Vitest)
	cd app && pnpm test

app: app-install typecheck lint test-app ## Everything CI's App job runs

file-size: ## Fail on a hand-written code file over 1000 lines
	.github/scripts/file-size.sh

pins: ## Print the hook patch's pins, which the Patch check compares
	$(TEST) $(CI_CONFIG) -- each_patch_prints_its_pins --nocapture | grep '^pin '

##@ With the dump (what main's Dump tests run after a merge)

.PHONY: test-dump test-derive test-after-merge guard rooms
test-dump: ## Every Rust test against the dump, optimised as main's suite builds it
	ZOOTR_AFTER_MERGE=1 $(TEST)

test-derive: ## Derive's ignored tests, which only the nightly sweep runs (about 5 min)
	cargo test -p zootr-derive --lib -- --ignored

test-after-merge: ## The Deku Tree's rooms and the object kinds' freshness tests (about 3 min)
	ZOOTR_AFTER_MERGE=1 cargo test -p zootr-derive --lib -- derive::

guard: ## Scan the checkout for game names written as text
	$(RUN) probe guard .

rooms: ## Build with a warning saying how full each hook room is
	ZOOTR_ROOMS=1 cargo build -p zootr-patch

##@ Generate (checked-in files, rewritten from code or the dump)

.PHONY: bindings schema api-lock always shared-spots tricks benchmark-file bypass-file mcp-tools derive derive-dungeons derive-all derive-kinds ap-export ap-compat changelog version
# The test rewrites a stale file and fails, so a second run confirms it.
bindings: ## Rewrite app/src/bindings.ts from the Tauri commands
	cargo test -q -p zootr-app --lib -- bindings_are_current || cargo test -q -p zootr-app --lib -- bindings_are_current

schema: ## Rewrite the logic files' JSON Schemas (crates/zootr-logic/schema)
	ZOOTR_LOGIC_SCHEMA=update cargo test -p zootr-logic --lib -- rules::schema

api-lock: ## Rewrite the locks a machine with no dump builds from (oot-api.lock, checks.lock, names.lock)
	$(RUN) api lock

always: ## Rewrite logic's always list (bare::always)
	ZOOTR_ALWAYS=update cargo test -p zootr-cli --test suite -- the_always_list_is_fresh

shared-spots: ## Rewrite the spots both ages have a copy of (holders::links)
	ZOOTR_SHARED_SPOTS=update cargo test -p zootr-cli --test suite -- the_shared_spots_list_is_fresh

tricks: ## Rewrite how many rules each Lens and tunic toggle covers (rules::tricks)
	ZOOTR_TRICKS=update cargo test -p zootr-cli --test suite -- the_tricks_list_is_fresh

benchmark-file: ## Rewrite the derive benchmark's matches (audits::benchmark)
	ZOOTR_BENCHMARK=update cargo test -p zootr-devtools --lib -- audits::benchmark

bypass-file: ## Rewrite bypass.tsv's open rows, keeping the ok ones
	ZOOTR_BYPASS=update cargo test -p zootr-devtools --lib -- audits::bypass

mcp-tools: ## Rewrite the play server's tool list (crates/zootr-mcp)
	ZOOTR_MCP_REWRITE_TOOLS=1 cargo test -p zootr-mcp --lib -- the_tool_list

derive: ## Derive room files from the dump (AREAS="deku-tree kokiri-forest")
	$(RUN) logic derive $(AREAS) $(ARGS)

derive-dungeons: ## Derive every dungeon's room files
	$(RUN) logic derive --dungeons $(ARGS)

derive-all: ## Derive every dungeon and overworld area (ARGS="--at-once 2")
	$(RUN) logic derive --all $(ARGS)

derive-kinds: ## Derive the object kinds (crates/zootr-logic/data/actors)
	$(RUN) logic derive --kinds $(ARGS)

ap-export: ## Export the AP world into ap/znx/data (dump.yml does this after each merge)
	ZOOTR_AP_TIMINGS=1 $(RUN) ap export $(ARGS)

ap-compat: ## Save the AP contract's snapshot (ap/testdata/compat.json)
	$(RUN) ap compat --write

changelog: ## Prepend the unreleased changelog (VERSION=0.33.0, needs git-cliff)
	@test -n "$(VERSION)" || { echo "VERSION=X.Y.Z is required"; exit 1; }
	git cliff --unreleased --tag v$(VERSION) --prepend CHANGELOG.md

version: ## Set the workspace version (VERSION=0.33.0)
	@test -n "$(VERSION)" || { echo "VERSION=X.Y.Z is required"; exit 1; }
	.github/scripts/set-version.sh $(VERSION)

##@ Logic audits

.PHONY: audit quest-gates bypass benchmark gated
audit: ## The room files' playtest queue
	$(RUN) logic audit $(ARGS)

quest-gates: ## Checks waiting on a quest step their rule names no word for
	$(RUN) logic quest-gates $(ARGS)

bypass: ## Gates logic reaches round without their need
	$(RUN) logic bypass $(ARGS)

benchmark: ## Hand entries against derive (ARGS="dodongos-cavern" or "--held-out DIR")
	$(RUN) logic benchmark $(ARGS)

gated: ## What closing every real jump costs each room file
	$(RUN) logic gated $(ARGS)

##@ Archipelago (ARCHIPELAGO or ZOOTR_ARCHIPELAGO names a checkout with its .venv)

.PHONY: ap-test ap-room ap-room-down ap-bench
ap-test: ## The world's tests and AP's general tests, as CI runs them
	@test -n "$(ARCHIPELAGO)" || { echo "ARCHIPELAGO=DIR is required"; exit 1; }
	rsync -a --delete ap/znx/ $(ARCHIPELAGO)/worlds/znx/
	cd $(ARCHIPELAGO) && .venv/bin/python -m pytest -n auto worlds/znx test/general

ap-room: ## Host a two-slot test multiworld and open Link's slot (ARGS="--preset defaults")
	$(RUN) ap room up $(ARGS)

ap-room-down: ## Stop the test multiworld
	$(RUN) ap room down

ap-bench: ## Time the export, generation, seed open and client pass, in release
	cargo run -q --release -p zootr-cli -- ap bench $(ARGS)

##@ CI only (runner scripts in .github/scripts, not run locally)

#  ci.yml              on each PR and push: Rust, Patch, File size, App, Archipelago
#  dump.yml            after each merge: AP export PR, dump suite (dump-suite.sh)
#  nightly.yml         08:00 UTC: the sweep, then the nightly release if green
#  release-pr.yml      opens the release PR: version bump and changelog
#  release.yml         on a version tag: apworld, app bundles, CLI, publish
#  dump-suite.sh       every dump test, after a merge or timed in the nightly sweep
#  dump-build.sh       the dump runner's shared build folder
#  ap-export.sh        the AP export on the dump runner
#  main-zootr.sh       builds main's zootr for the PR name guard
#  name-guard.sh       the PR's name guard, with main's zootr
#  patch-pins.sh       the Patch check: pins across OSes and main
#  patch-label.sh      whether the PR carries the patch label
#  main-red.sh         opens or closes the main-red issue
#  draft-ready.sh      a draft release once every platform is in
#  ap-compat-line.sh   the AP contract line release notes end with
#  pinned-toolchain.sh installs rust-toolchain.toml's toolchain alone
