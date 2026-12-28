.PHONY: check check-rust check-web layout decisions release-notes scripts fmt lint test test-side-by-side web adapter engines wire build release linux linux-clean

# What CI runs on Linux, in a job for each half.
check: check-rust check-web
check-rust: layout decisions release-notes scripts fmt lint test
check-web: web adapter

# Only the boundaries between the folders.
layout:
	./scripts/check-layout.sh

# The files of references/decisions, their links and their index, and the test of what checks them.
decisions:
	node scripts/decisions.mjs check
	node --test scripts/decisions.test.mjs

# The test of what checks the notes of a release, and of the notes there are.
release-notes:
	node --test scripts/release-notes.test.mjs

# The test of what runs the tests side by side, without a build.
scripts:
	node --test scripts/test-side-by-side.test.mjs

fmt:
	cargo fmt --all --check

lint:
	cargo clippy --locked --workspace --all-targets --all-features -- -D warnings

# Cargo builds every program that a test starts before it runs the first test, so the tests build none.
test:
	HOPPER_TEST_ALL_BUILT=1 cargo test --locked --workspace --all-features

# The same tests with the slow programs at once, without cargo once all is built. CI runs it on macOS.
test-side-by-side:
	./scripts/test-side-by-side.sh

# Its own checks are the `check:` scripts in web/package.json, and they run side by side.
web:
	cd web && pnpm install --frozen-lockfile && pnpm check

# The types and lint of every engine's adapter. What they do is tested with their engines.
adapter:
	set -e; for each in agents/*/adapter; do (cd $$each && pnpm install --frozen-lockfile && pnpm check); done

# The tests of every engine with the real programs, where a missing one is a failure. `ENGINE=<folder in agents>` takes
# one. references/testing.md says when CI runs them.
engines:
	failed=0; for each in agents/$(or $(ENGINE),*)/recipe; do \
		(cd $$each && HOPPER_REQUIRE_ALL=1 cargo test --locked --all-features --no-fail-fast) || failed=1; \
	done; exit $$failed

# The binary with the web app inside, in target/release/hopper.
build:
	cd web && pnpm install --frozen-lockfile && pnpm build
	cargo build --locked --release -p hopper

# The release file for this machine, in target/release-files. Uploads nothing.
release:
	./scripts/release.sh

# What CI runs on Linux, in a container, from a Mac. It needs podman. references/testing.md says when to use it.
linux:
	./scripts/linux.sh

# Removes what `make linux` keeps.
linux-clean:
	./scripts/linux.sh clean

# Writes the examples that the web app checks its types against. Run it after changing crates/protocol.
wire:
	HOPPER_WRITE_WIRE=1 cargo test --locked -p hopper-protocol --test wire_examples
