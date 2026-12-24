# Run 'make help' to see guidance on usage of this Makefile

_HOST_TARGET = $(shell rustc --print host-tuple)
_CARGO_TOML_VERSION = $(shell grep 'version =' Cargo.toml | sed 's/version = "\(.*\)"/\1/')
_DATE = $(shell date +%F)
_RUST_ARGS_BASE ?= --locked
_RUST_ARGS = ${_RUST_ARGS_BASE} --features bcf_cc1352p7,zepto_uart
_RUST_ARGS_CLI = ${_RUST_ARGS} --features dfu
_RUST_ARGS_GUI = ${_RUST_ARGS} --features sd
_PACKAGER_ARGS = --profile $(CARGO_PROFILE) -vvv --verbose
_CARGO_CHECK ?= $(CARGO_PATH) $(if $(shell cargo clippy --version >/dev/null 2>&1 && echo yes),clippy,check) --all-targets
_CARGO_CHECK_NON_WORKSPACE_FLAGS ?=
_ARCH = $(firstword $(subst -, ,$(TARGET)))
_APPIMAGETOOL_ARGS =
# Resolve a runtime library's path via the linker cache (distro-agnostic: /usr/lib/<triple>, /lib64, ...)
_LDCONFIG_ARCH = $(if $(filter aarch64,$(APPIMAGE_ARCH)),AArch64,x86-64)
_find_lib = $(or $(shell ldconfig -p | awk '$$1 == "$(1)" && /$(_LDCONFIG_ARCH)/ { print $$NF; exit }'),$(error $(1) not found in ldconfig cache))
_DEST_VERSION = $(VERSION)
_DIOXUS_CLI = $(shell which dx)
_ANTORA_IMAGE = ghcr.io/beagleboard/antora-docker:main
# Antora rejects a worktree's .git file, so worktrees build from a dereferenced
# copy of the docs staged in its own git repo. Normal clones build in place.
_DOCS_IN_WORKTREE = $(shell test -f .git && echo 1)
_DOCS_DIR = $(if $(_DOCS_IN_WORKTREE),target/docs,.)

_CLI_BIN = target/${TARGET}/$(CARGO_PROFILE)/bb-imager-cli
_CLI_COMP_BASH = bb-imager-cli/dist/.target/shell-comp/bb-imager-cli.bash
_CLI_COMP_ZSH = bb-imager-cli/dist/.target/shell-comp/_bb-imager-cli
_CLI_MAN = bb-imager-cli/dist/.target/man/bb-imager-cli.1.gz
# Man pages and shell completions are emitted by bb-imager-cli's build script into its OUT_DIR.
# The build-dir layout is not stable, and stale outputs from other feature sets linger, so take the
# OUT_DIR Cargo reports for the last build. cross mounts the target dir at /target in its container.
# Non-JSON lines are skipped: cross prints its own messages to stdout when verbose.
_CLI_BUILD_JSON = target/$(TARGET)/bb-imager-cli-build.json
_CLI_OUT_DIR = $(patsubst /target/%,target/%,$(shell jq -rR 'fromjson? | select(.reason == "build-script-executed" and (.package_id | contains("bb-imager-cli"))) | .out_dir' $(_CLI_BUILD_JSON) 2>/dev/null))

_GUI_BIN = target/${TARGET}/$(CARGO_PROFILE)/bb-imager-gui
_GUI_PORTABLE_EXE = bb-imager-gui/dist/bb-imager-gui_$(VERSION)_$(word 1,$(subst -, ,$(TARGET))).exe

## variable: GUI_NAME: Change name for GUI related files.
GUI_NAME ?= BeagleBoardImager
## variable: CARGO_PATH: Path to cargo binary
CARGO_PATH ?= $(shell which cargo)
## variable: RUST_BUILDER: The Rust builder to use. Possble choices - cargo (default), cross.
RUST_BUILDER ?= $(CARGO_PATH)
## variable: CARGO_PROFILE: Cargo profile for builds and packages: release (default) or dist (LTO, for shipped packages).
CARGO_PROFILE ?= release
## variable: VERSION: Release versions for bb-imager-cli and bb-imager-gui
VERSION := $(if $(strip $(VERSION)),$(VERSION),$(_CARGO_TOML_VERSION))
## variable: PRE_RELEASE: Flag to denote if this is not a stable version.
PRE_RELEASE ?= 1
## variable: NO_BUILD: Do not build any packages. Useful for cross builds in CI.
NO_BUILD ?= 0
## variable: VERBOSE: Enable verbose logging.
VERBOSE ?= 0
## variable: OFFLINE: Should be used when building flatpak.
OFFLINE ?= 0
## variable: WERROR: Treat compiler and clippy warnings as errors (used by CI).
WERROR ?= 0
## variable: PREFIX: Install Prefix
PREFIX ?= /usr/local
## variable: BINDIR: Directory to install binary
BINDIR ?= $(PREFIX)/bin
## variable: MANDIR: Directory to install manpages
MANDIR ?= $(PREFIX)/share/man
## variable: BASH_COMPLETIONDIR: Directory to install bash completions
BASH_COMPLETIONDIR ?= $(PREFIX)/share/bash-completion/completions
## variable: ZSH_COMPLETIONDIR: Directory to install zsh completions
ZSH_COMPLETIONDIR ?= $(PREFIX)/share/zsh/site-functions
## variable: UDEV_RULESDIR: Directory to install udev rules to
UDEV_RULESDIR ?= /etc/udev/rules.d
## variable: ICONS_DIR: Directory to install icons to.
ICONS_DIR ?= $(PREFIX)/share/icons
## variable: DESKTOP_DIR: Directory to install desktop entry to
DESKTOP_DIR ?= $(PREFIX)/share/applications
## variable: METAINFO_DIR: Directory to install metainfo file.
METAINFO_DIR ?= $(PREFIX)/share/metainfo
## variable: TARGET: Compilation Target. Default = host
TARGET ?= $(_HOST_TARGET)
## variable: PB2_MSPM0: Enable pb2_mspm0 feature. Only used in CLI.
PB2_MSPM0 ?= 0
## variable: ZEPTO_I2C: Enable zepto_i2c feature. Only supported in CLI.
ZEPTO_I2C ?= $(if $(findstring linux,$(TARGET)),1)
## variable: BCF_MSP430: Enable bcf_msp430 feature. Only disabled in snap package.
BCF_MSP430 ?= 1
## variable: SYSTEM_DEPS: Use system dependencies. Mainly for linux.
SYSTEM_DEPS ?= 0
## variable: SHARED_HIDRAW: Use system hidraw. Requires rather recent version of hidraw.
SHARED_HIDRAW ?= 0
## variable: UPDATER: Enable updater feature in GUI.
UPDATER ?= 0
## variable: SANDBOXED: Build the GUI for a sandbox (Flatpak/snap), which shows the first-run udev notice.
SANDBOXED ?= 0
## variable: NOTIFY_RUST: Use notify-rust for notification. Not needed when using xdg-portal on linux.
NOTIFY_RUST ?= 1
## variable: APPIMAGE_ARCH: Target arch for Appimage
APPIMAGE_ARCH ?= $(_ARCH)
## variable: APPIMAGE_RELEASE_TAG: Release tag for update info
APPIMAGE_RELEASE_TAG ?=
## variable: CONTAINER: Container runtime used to build docs. podman if found, else docker.
CONTAINER ?= $(or $(shell which podman 2>/dev/null),docker)

# Allow skipping build step
ifeq ($(NO_BUILD),1)
RUST_BUILD = @true
else
RUST_BUILD = $(RUST_BUILDER) build
endif

# Add verbose flag is needed
ifeq ($(VERBOSE),1)
	_RUST_ARGS_BASE += --verbose
endif

# Add zepto_i2c feature
ifeq ($(ZEPTO_I2C),1)
	_RUST_ARGS += --features zepto_i2c
endif

# Add bcf_msp430 feature
ifeq ($(BCF_MSP430),1)
	_RUST_ARGS += --features bcf_msp430
endif

# Add system-deps feature
ifeq ($(SYSTEM_DEPS),1)
	_RUST_ARGS += --no-default-features
	_RUST_ARGS_GUI += --features system-deps
endif

# Add shared-hidraw feature
ifeq ($(SHARED_HIDRAW),1)
	_RUST_ARGS += --features shared-hidraw
else
	_RUST_ARGS += --features static-hidraw
endif

# Add offline flag is needed
ifeq ($(OFFLINE),1)
	_RUST_ARGS_BASE += --offline
endif

# Fail on warnings. Exported so recipes that re-enter `$(MAKE) check` inherit it.
ifeq ($(WERROR),1)
export RUSTFLAGS += -Dwarnings
endif

# Add pb2_mspm0 feature
ifeq ($(PB2_MSPM0),1)
	_RUST_ARGS_CLI += --features pb2_mspm0
endif

# Add updater feature
ifeq ($(UPDATER),1)
	_RUST_ARGS_GUI += --features updater
endif

# Enable the sandboxed udev notice for Flatpak/snap package builds.
ifeq ($(SANDBOXED),1)
	_RUST_ARGS_GUI += --features sandboxed
endif

# Add pre-relase feature
ifeq ($(PRE_RELEASE),1)
	_RUST_ARGS_GUI += --features pre-release
	_DEST_VERSION = alpha
endif

# Add NOTIFY_RUST feature
ifeq ($(NOTIFY_RUST),1)
	_RUST_ARGS_GUI += --features notify-rust
endif

ifneq ($(APPIMAGE_RELEASE_TAG),)
	_APPIMAGETOOL_ARGS += -u "gh-releases-zsync|beagleboard|bb-imager-rs|${APPIMAGE_RELEASE_TAG}|BeagleBoard_Imager-*-${APPIMAGE_ARCH}.AppImage.zsync"
endif

## build: build: Build both CLI and GUI
.PHONY: build
build: build-cli build-gui

## install: install: Install both CLI and GUI. Expects things to be built first.
.PHONY: install
install: install-cli install-gui

## install: uninstall: Uninstall both CLI and GUI.
.PHONY: uninstall
uninstall: uninstall-cli uninstall-gui

## housekeeping: help: Display this help message
.PHONY: help
help:
	@echo "A list of available targets and variables"
	@echo
	@awk -F': ' ' \
		/^## / { \
			sub(/^## /, ""); \
			g = $$1; \
			if (!(g in seen)) { seen[g]; order[++n] = g } \
			d = $$0; \
			sub(/^[^:]*: [^:]*: /, "", d); \
			out[g] = out[g] sprintf("    %-40s\033[34m# %s\033[0m\n", $$2, d) \
		} \
		END { \
			for (i = 1; i <= n; i++) \
				printf "    \033[33m[%s]\033[0m\n%s\n", order[i], out[order[i]] \
		}' $(firstword $(MAKEFILE_LIST))

## housekeeping: clean: Clean the project files
.PHONY: clean
clean:
	$(info "Cleaning the project...")
	$(CARGO_PATH) clean
	rm -rf target
	rm -rf bb-imager-gui/dist
	rm -rf bb-imager-cli/dist
	rm -rf cargo-vendor.tar.zst
	rm -rf vendor .cargo
	rm -f *.snap
	rm -f *.zst

## housekeeping: packaging-checks: Some checks to ensure good packaging
.PHONY: package-checks
package-checks:
	$(info Perform some checks before packaging)
ifneq (${VERSION}, ${_CARGO_TOML_VERSION})
	$(error ${VERSION} != ${_CARGO_TOML_VERSION})
endif

_check_common:
	$(_CARGO_CHECK) --all-features --workspace --exclude bb-flasher-bcf --exclude bb-flasher \
		--exclude bb-imager-gui --exclude bb-imager-cli --exclude bb-config --exclude bb-downloader \
		--exclude bb-iced-widgets --exclude bb-imager-gui-ui --exclude bb-os-list-generator \
		--exclude bb-imager-db --exclude bb-imager-persistence --exclude bb-imager-core \
		--exclude bb-imager-tui-ui
	$(_CARGO_CHECK) $(_CARGO_CHECK_NON_WORKSPACE_FLAGS) -p bb-flasher-bcf --features msp430,static
# bb-flasher is not on crates.io yet, so semver-checks has no baseline for it.
	$(_CARGO_CHECK) $(_CARGO_CHECK_NON_WORKSPACE_FLAGS) -p bb-flasher --features bcf,bcf_msp430,pb2_mspm0,dfu,static,mspm0_uart,mspm0_i2c,piped_image,sd

_check_cli:
	$(_CARGO_CHECK) $(_CARGO_CHECK_NON_WORKSPACE_FLAGS) -p bb-imager-cli ${_RUST_ARGS_CLI} --features pb2_mspm0,zepto_i2c

_check_gui_common:
	$(_CARGO_CHECK) --all-features -p bb-config -p bb-downloader

_check_gui: _check_gui_common
	$(_CARGO_CHECK) --all-features -p bb-iced-widgets -p bb-imager-gui-ui -p bb-os-list-generator -p bb-imager-db -p bb-imager-persistence -p bb-imager-core
	$(_CARGO_CHECK) $(_CARGO_CHECK_NON_WORKSPACE_FLAGS) -p bb-imager-gui ${_RUST_ARGS_GUI} --features updater,zepto_i2c,pre-release

_check_tui: _check_gui_common
	$(_CARGO_CHECK) --all-features -p bb-imager-tui-ui

## housekeeping: fmt-check: Check formatting of all crates.
.PHONY: fmt-check
fmt-check:
	$(CARGO_PATH) fmt --all --check

## housekeeping: check: Run code quality checks.
.PHONY: check
check: fmt-check check-cli check-gui check-tui

## housekeeping: check-cli: Run code quality checks on CLI.
.PHONY: check-cli
check-cli: _check_common _check_cli

## housekeeping: check-gui: Run code quality checks on GUI.
.PHONY: check-gui
check-gui: _check_common _check_gui

## housekeeping: check-tui: Run code quality checks on TUI.
.PHONY: check-tui
check-tui: _check_common _check_tui

## housekeeping: test: Run tests on workspace
.PHONY: test
test:
	$(MAKE) check _CARGO_CHECK="${CARGO_PATH} test"

## housekeeping: test-cli: Run tests on CLI.
.PHONY: test-cli
test-cli:
	$(MAKE) check-cli _CARGO_CHECK="${CARGO_PATH} test"

## housekeeping: test-gui: Run tests on GUI.
.PHONY: test-gui
test-gui:
	$(MAKE) check-gui _CARGO_CHECK="${CARGO_PATH} test"

## housekeeping: test-tui: Run tests on TUI.
.PHONY: test-tui
test-tui:
	$(MAKE) check-tui _CARGO_CHECK="${CARGO_PATH} test"

## setup: setup-debian-deps: Install debian dependencies for building. For creating packages, also run setup-packaging-deps
.PHONY: setup-debian-deps
setup-debian-deps:
	$(info "Installing Debian dependencies")
	sudo apt-get update -y
	sudo apt-get install -y --no-install-recommends libudev-dev libssl-dev libsqlite3-dev liblzma-dev libhidapi-dev desktop-file-utils libxkbcommon-x11-0 jq

## setup: setup-fedora-deps: Install Fedora Linux dependencies for building. For creating packages, also run setup-packaging-deps
.PHONY: setup-fedora-deps
setup-fedora-deps:
	$(info "Installing Fedora dependencies")
	sudo dnf install -y openssl-devel systemd-devel xz-devel clang sqlite-devel libxkbcommon libxkbcommon-x11 hidapi-devel desktop-file-utils jq

## setup: setup-packaging-deps: Install dependencies for generting packages.
.PHONY: setup-packaging-deps
setup-packaging-deps:
	$(info "Installing dependencies required for packaging")
ifneq ($(findstring linux,$(TARGET)),)
	mkdir -p ~/.local/bin
	wget -O ~/.local/bin/appimagetool https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-$(APPIMAGE_ARCH).AppImage
	chmod +x ~/.local/bin/appimagetool
	appimagetool --version
endif
	$(CARGO_PATH) install cargo-packager --locked --git https://github.com/crabnebula-dev/cargo-packager.git

## housekeeping: package-rename: Replace package version with `_alpha_`. Intended for use in CI.
.PHONY: package-rename-alpha
package-rename:
	for pkg in gui cli service; do \
		if [ -d bb-imager-$$pkg/dist ]; then \
			for file in bb-imager-$$pkg/dist/*; do \
				if [ "$${file##*.}" = "msixbundle" ]; then \
					mv "$$file" "$$(echo "$$file" | sed -E 's/_[0-9]+\.[0-9]+\.[0-9]+\.[0-9]+_/_alpha_/')"; \
				else \
					mv "$$file" "$$(echo "$$file" | sed -E 's/_[0-9]+\.[0-9]+\.[0-9]+_/_alpha_/')"; \
				fi; \
			done \
		fi \
	done

## housekeeping: version-bump: Bump version
.PHONY: version-bump
version-bump:
	$(info Bumping version)
ifeq (${VERSION}, ${_CARGO_TOML_VERSION})
	$(error ${VERSION} == ${_CARGO_TOML_VERSION})
endif
	sed -i '/\[workspace.package\]/,/^\[/{s/^\s*version\s*=.*/version = "${VERSION}"/}' Cargo.toml
	sed -i "s/^version: .*/version: ${VERSION}/" snapcraft.cli.yaml
	sed -i "s/^version: .*/version: ${VERSION}/" snapcraft.gui.yaml
	sed -i "s/^version: .*/version: ${VERSION}/" docs/antora.yml
	sed -i '/<releases>/a \
\t\t<release version="$(VERSION)" date="$(_DATE)">\
\t\t\t<url>https://github.com/beagleboard/bb-imager-rs/releases/tag/$(VERSION)</url>\
\t\t</release>' bb-imager-gui/assets/packages/linux/flatpak/org.beagleboard.imagingutility.metainfo.xml
	sed -i -E "s/^[[:space:]]*Version=\"[^\"]+\"/    Version=\"${VERSION}.0\"/" bb-imager-gui/Package.appxmanifest
	sed -i -E "s/(<assemblyIdentity[[:space:]]+version=\")[^\"]*(\")/\1${VERSION}.0\2/" bb-imager-gui/assets/packages/windows/gui.exe.manifest
	cargo build
	$(info Showing Diff)
	git diff
	@while [ -z "$$CONTINUE" ]; do \
		read -r -p "Create git commit and tag [y/N]: " CONTINUE; \
	done ; \
	[ $$CONTINUE = "y" ] || [ $$CONTINUE = "Y" ] || (echo "Aborting."; exit 1;)
	git add Cargo.toml Cargo.lock bb-imager-gui/assets/packages/linux/flatpak/org.beagleboard.imagingutility.metainfo.xml docs/antora.yml \
		snapcraft.*.yaml bb-imager-gui/Package.appxmanifest bb-imager-gui/assets/packages/windows/gui.exe.manifest
	git commit -s -m "Bump version to ${VERSION}"
	git tag ${VERSION}

package-cli-deb: build-cli
	$(CARGO_PATH) packager -p bb-imager-cli --target $(TARGET) $(_PACKAGER_ARGS) -f deb

package-cli-pacman: build-cli
	mkdir -p bb-imager-cli/dist/bb-imager-cli
	$(MAKE) install-cli DESTDIR=bb-imager-cli/dist/bb-imager-cli  PREFIX=/usr
	cd bb-imager-cli/dist && tar --zstd -cvf bb-imager-cli_${VERSION}_${_ARCH}.tar.zst bb-imager-cli
	rm -rf bb-imager-cli/dist/bb-imager-cli

package-gui-deb: build-gui
	$(CARGO_PATH) packager -p bb-imager-gui --target $(TARGET) ${_PACKAGER_ARGS} -f deb

package-gui-pacman: build-gui
	mkdir -p bb-imager-gui/dist/bb-imager-gui
	$(MAKE) install-gui DESTDIR=bb-imager-gui/dist/bb-imager-gui  PREFIX=/usr
	cd bb-imager-gui/dist && tar --zstd -cvf bb-imager-gui_${VERSION}_${_ARCH}.tar.zst bb-imager-gui
	rm -rf bb-imager-gui/dist/bb-imager-gui

package-gui-appimage: build-gui
	mkdir -p bb-imager-gui/dist
	$(MAKE) _install_gui PREFIX=/usr DESTDIR=bb-imager-gui/dist/org.beagleboard.imagingutility.AppDir GUI_NAME=org.beagleboard.imagingutility
	install -Dm755 bb-imager-gui/assets/packages/linux/appimage/AppRun bb-imager-gui/dist/org.beagleboard.imagingutility.AppDir/AppRun
	install -Dm644 -t bb-imager-gui/dist/org.beagleboard.imagingutility.AppDir/usr/lib $(call _find_lib,libxkbcommon-x11.so.0) $(call _find_lib,libxcb-xkb.so.1)
	ln -srf bb-imager-gui/dist/org.beagleboard.imagingutility.AppDir/usr/share/applications/org.beagleboard.imagingutility.desktop bb-imager-gui/dist/org.beagleboard.imagingutility.AppDir/org.beagleboard.imagingutility.desktop
	ln -srf bb-imager-gui/dist/org.beagleboard.imagingutility.AppDir/usr/share/icons/hicolor/128x128/apps/org.beagleboard.imagingutility.png bb-imager-gui/dist/org.beagleboard.imagingutility.AppDir/org.beagleboard.imagingutility.png
	ln -srf bb-imager-gui/dist/org.beagleboard.imagingutility.AppDir/usr/share/metainfo/org.beagleboard.imagingutility.metainfo.xml bb-imager-gui/dist/org.beagleboard.imagingutility.AppDir/usr/share/metainfo/org.beagleboard.imagingutility.appdata.xml
	cd bb-imager-gui/dist && appimagetool $(_APPIMAGETOOL_ARGS) org.beagleboard.imagingutility.AppDir BeagleBoard_Imager-$(_DEST_VERSION)-$(APPIMAGE_ARCH).AppImage
	rm -rf bb-imager-gui/dist/org.beagleboard.imagingutility.AppDir

package-gui-dmg: build-gui
	$(CARGO_PATH) packager -p bb-imager-gui --target $(TARGET) ${_PACKAGER_ARGS} -f dmg

package-gui-wix: build-gui
	$(CARGO_PATH) packager -p bb-imager-gui --target $(TARGET) ${_PACKAGER_ARGS} -f wix

define package-linux-x86_64_aarch64
	$(info Building packages for $(1))
	$(MAKE) package-gui-appimage TARGET=$(1) UPDATER=1
endef

## package: package-x86_64-unknown-linux-gnu: Create all packages for x86_64-unknown-linux-gnu
.PHONY: package-x86_64-unknown-linux-gnu
package-x86_64-unknown-linux-gnu: package-checks
	$(call package-linux-x86_64_aarch64,x86_64-unknown-linux-gnu)
	$(MAKE) package-cli-deb package-cli-pacman TARGET=x86_64-unknown-linux-gnu

## package: package-aarch64-unknown-linux-gnu: Create all packages for aarch64-unknown-linux-gnu
.PHONY: package-aarch64-unknown-linux-gnu
package-aarch64-unknown-linux-gnu: package-checks
	$(call package-linux-x86_64_aarch64,aarch64-unknown-linux-gnu)
	$(MAKE) package-cli-deb package-cli-pacman TARGET=aarch64-unknown-linux-gnu PB2_MSPM0=1

## package: package-x86_64-apple-darwin: Create all packages for x86_64-apple-darwin
.PHONY: package-x86_64-apple-darwin
package-x86_64-apple-darwin: package-checks
	$(info Building packages for x86_64-apple-darwin)
	$(MAKE) package-gui-dmg TARGET=x86_64-apple-darwin UPDATER=1

## package: package-aarch64-apple-darwin: Create all packages for aarch64-apple-darwin
.PHONY: package-aarch64-apple-darwin
package-aarch64-apple-darwin: package-checks
	$(info Building packages for aarch64-apple-darwin)
	$(MAKE) package-gui-dmg TARGET=aarch64-apple-darwin UPDATER=1

## package: package-x86_64-pc-windows-msvc: Create all packages for x86_64-pc-windows-msvc
.PHONY: package-x86_64-pc-windows-msvc
package-x86_64-pc-windows-msvc: package-checks
	$(MAKE) package-gui-portable-exe package-gui-wix TARGET=x86_64-pc-windows-msvc UPDATER=1

## package: package-aarch64-pc-windows-msvc: Create all packages for aarch64-pc-windows-msvc
.PHONY: package-aarch64-pc-windows-msvc
package-aarch64-pc-windows-msvc: package-checks
	$(MAKE) package-gui-portable-exe TARGET=aarch64-pc-windows-msvc UPDATER=1

## package: package-bundle-pc-windows-msvc: Create aarch64 + x64 msixbundle for Windows.
.PHONY: package-bundle-pc-windows-msvc
package-bundle-pc-windows-msvc:
	$(MAKE) build-gui TARGET=aarch64-pc-windows-msvc
	$(MAKE) build-gui TARGET=x86_64-pc-windows-msvc
	mkdir -p bb-imager-gui/dist/windows-temp/{x64,aarch64}
	cp target/aarch64-pc-windows-msvc/$(CARGO_PROFILE)/bb-imager-gui bb-imager-gui/dist/windows-temp/aarch64/
	cp target/x86_64-pc-windows-msvc/$(CARGO_PROFILE)/bb-imager-gui bb-imager-gui/dist/windows-temp/x64/
	winapp manifest update-assets bb-imager-gui-ui/assets/icons/icon.png --manifest bb-imager-gui/Package.appxmanifest
	winapp pack --manifest bb-imager-gui/Package.appxmanifest bb-imager-gui/dist/windows-temp/aarch64/ bb-imager-gui/dist/windows-temp/x64/
	rm -rf bb-imager-gui/dist/windows-temp
	mv *.msixbundle bb-imager-gui/dist/

## package: package-armv7-unknown-linux-gnueabihf: Create all packages for armv7-unknown-linux-gnueabihf
.PHONY: package-armv7-unknown-linux-gnueabihf
package-armv7-unknown-linux-gnueabihf: package-checks
	$(info Building packages for armv7-unknown-linux-gnueabihf)
	$(MAKE) package-cli-deb package-cli-pacman TARGET=armv7-unknown-linux-gnueabihf

vendor: Cargo.lock
	$(info Create tarball of all deps)
	mkdir -p .cargo
	$(CARGO_PATH) vendor ${_RUST_ARGS_BASE} > .cargo/config.toml

cargo-vendor.tar.zst: vendor
	tar --zstd -cvf cargo-vendor.tar.zst .cargo vendor

## housekeeping: vendor-deps: Create tarball of dependencies
.PHONY: vendor-deps
vendor-deps: cargo-vendor.tar.zst

## housekeeping: coverage: Check test coverage
.PHONY: coverage
coverage:
	$(info Check test coverage)
	$(MAKE) check _CARGO_CHECK="${CARGO_PATH} llvm-cov"

.PHONY: _build-cli-bin
_build-cli-bin:
	$(info Build CLI for $(TARGET))
	mkdir -p $(dir $(_CLI_BUILD_JSON))
	$(RUST_BUILD) --profile $(CARGO_PROFILE) -p bb-imager-cli --target $(TARGET) $(_RUST_ARGS_CLI) --message-format=json-render-diagnostics > $(_CLI_BUILD_JSON)

.PHONY: _build-cli-comp
_build-cli-comp: _build-cli-bin
	$(info Copy CLI shell completion)
	@test -n "$(_CLI_OUT_DIR)" || { echo "bb-imager-cli build output not found; build the CLI first" >&2; exit 1; }
	rm -rf bb-imager-cli/dist/.target/shell-comp
	mkdir -p bb-imager-cli/dist/.target/shell-comp
	cp $(_CLI_OUT_DIR)/shell-comp/* bb-imager-cli/dist/.target/shell-comp/

.PHONY: _build-cli-man
_build-cli-man: _build-cli-bin
	$(info Copy CLI manpages)
	@test -n "$(_CLI_OUT_DIR)" || { echo "bb-imager-cli build output not found; build the CLI first" >&2; exit 1; }
	rm -rf bb-imager-cli/dist/.target/man
	mkdir -p bb-imager-cli/dist/.target/man
	cp $(_CLI_OUT_DIR)/man/*.1 bb-imager-cli/dist/.target/man/
	gzip -f bb-imager-cli/dist/.target/man/*.1

## build: build-gui: Build GUI.
.PHONY: build-gui
build-gui:
	$(info Build GUI for $(TARGET))
	$(RUST_BUILD) --profile $(CARGO_PROFILE) -p bb-imager-gui --target $(TARGET) $(_RUST_ARGS_GUI)

## build: build-cli: Build CLI and complementary stuff.
.PHONY: build-cli
build-cli: _build-cli-bin _build-cli-man _build-cli-comp

## install: install-cli: Install CLI. Intended for use in Linux
.PHONY: install-cli
install-cli:
	$(info Install CLI)
	install -Dm755 $(_CLI_BIN) $(DESTDIR)$(BINDIR)/bb-imager-cli
	mkdir -p $(DESTDIR)$(MANDIR)/man1
	install -m644 bb-imager-cli/dist/.target/man/*.gz $(DESTDIR)$(MANDIR)/man1/
	install -Dm644 $(_CLI_COMP_BASH) $(DESTDIR)$(BASH_COMPLETIONDIR)/bb-imager-cli
	install -Dm644 $(_CLI_COMP_ZSH) $(DESTDIR)$(ZSH_COMPLETIONDIR)/_bb-imager-cli

## install: uninstall-cli: Uninstall CLI. Intended for use in Linux
.PHONY: uninstall-cli
uninstall-cli:
	$(info Uninstall CLI)
	rm -f $(DESTDIR)$(BINDIR)/bb-imager-cli
	rm -f $(DESTDIR)$(MANDIR)/man1/bb-imager-cli*.gz
	rm -f $(DESTDIR)$(BASH_COMPLETIONDIR)/bb-imager-cli
	rm -f $(DESTDIR)$(ZSH_COMPLETIONDIR)/_bb-imager-cli

_install_gui:
	$(info Install GUI)
	install -Dm755 $(_GUI_BIN) $(DESTDIR)$(BINDIR)/bb-imager-gui
	install -Dm644 bb-imager-gui/assets/packages/linux/BeagleBoardImager.desktop $(DESTDIR)$(DESKTOP_DIR)/$(GUI_NAME).desktop
	desktop-file-edit --set-icon=$(GUI_NAME) $(DESTDIR)$(DESKTOP_DIR)/$(GUI_NAME).desktop
	install -Dm644 bb-imager-gui-ui/assets/icons/icon.png $(DESTDIR)$(ICONS_DIR)/hicolor/128x128/apps/$(GUI_NAME).png
	install -Dm644 bb-imager-gui/assets/packages/linux/flatpak/org.beagleboard.imagingutility.metainfo.xml $(DESTDIR)$(METAINFO_DIR)/$(GUI_NAME).metainfo.xml

## install: install-gui: Install GUI. Intended for use in Linux.
.PHONY: install-gui
install-gui: _install_gui
	install -Dm644 bb-imager-gui/assets/packages/linux/udev/10-beagle.rules $(DESTDIR)$(UDEV_RULESDIR)/10-beagle.rules

_fetch-gui-deps:
	$(CARGO_PATH) fetch ${_RUST_ARGS_BASE} --manifest-path bb-imager-gui/Cargo.toml

## package: package-gui-flatpak: Build and install package in flatpak. Intended for use in flatpak manifest.
.PHONY: package-gui-flatpak
package-gui-flatpak:
	$(MAKE) _fetch-gui-deps build-gui _install_gui SYSTEM_DEPS=1 PREFIX=${FLATPAK_DEST} GUI_NAME=${FLATPAK_ID} OFFLINE=1 NOTIFY_RUST=0 SANDBOXED=1 CARGO_PROFILE=dist

## install: uninstall-gui: Uninstall GUI. Intended for use in Linux.
.PHONY: uninstall-gui
uninstall-gui:
	$(info Uninstall GUI)
	rm -f $(DESTDIR)$(BINDIR)/bb-imager-gui
	rm -f $(DESTDIR)$(UDEV_RULESDIR)/10-beagle.rules
	rm -f $(DESTDIR)$(DESKTOP_DIR)/$(GUI_NAME).desktop
	rm -f $(DESTDIR)$(ICONS_DIR)/hicolor/128x128/apps/$(GUI_NAME).png
	rm -f $(DESTDIR)$(METAINFO_DIR)/$(GUI_NAME).metainfo.xml

## package: package-gui-portable-exe: Build portable exe for GUI.
.PHONY: package-gui-portable-exe
package-gui-portable-exe: build-gui
	$(info Building portable windows exe for $(TARGET))
	mkdir -p bb-imager-gui/dist
	cp $(_GUI_BIN) $(_GUI_PORTABLE_EXE)

## package: package-host: Build all packages for host platform.
.PHONY: package-host
package-host: package-$(_HOST_TARGET)

## package: package-cli-snap: Build snap package for CLI.
.PHONY: package-cli-snap
package-cli-snap:
	$(info Build snap package for CLI)
	ln -sf snapcraft.cli.yaml snapcraft.yaml
	snapcraft pack -v
	unlink snapcraft.yaml

## package: package-gui-snap: Build snap package for GUI.
.PHONY: package-gui-snap
package-gui-snap:
	$(info Build snap package for GUI)
	ln -sf snapcraft.gui.yaml snapcraft.yaml
	snapcraft pack -v
	unlink snapcraft.yaml

## housekeeping: debug-gui: Run GUI in debug mode. Provides access to comet with F12.
.PHONY: debug-gui
debug-gui:
	$(_DIOXUS_CLI) serve -p bb-imager-gui ${_RUST_ARGS_GUI} --features debug

## housekeeping: profile-gui: Use heaptrace to profile GUI.
.PHONY: profile-gui
profile-gui:
	$(RUST_BUILD) --profile profiling -p bb-imager-gui --target $(TARGET) $(_RUST_ARGS_GUI)
	heaptrack target/${TARGET}/profiling/bb-imager-gui

## docs: docs: Build the Antora docs site into build/site (target/docs/build/site in a worktree).
.PHONY: docs
docs:
	$(info Build docs)
ifeq ($(_DOCS_IN_WORKTREE),1)
	rm -rf $(_DOCS_DIR)
	mkdir -p $(_DOCS_DIR)
	cp -rL docs antora-playbook-local.yml $(_DOCS_DIR)/
	git -C $(_DOCS_DIR) init -q
	git -C $(_DOCS_DIR) add -A
	git -C $(_DOCS_DIR) -c user.name=docs -c user.email=docs@localhost commit -q -m docs
endif
	$(CONTAINER) run --rm -t -v $(abspath $(_DOCS_DIR)):/antora:Z $(_ANTORA_IMAGE) antora-playbook-local.yml --stacktrace

## docs: docs-serve: Build and serve the docs site on localhost port 8000.
.PHONY: docs-serve
docs-serve: docs
	python3 -m http.server --directory $(_DOCS_DIR)/build/site

## preview: preview-gui-review: Preview GUI Review page.
.PHONY: preview-gui-review
preview-gui-review:
	$(_DIOXUS_CLI) serve -p bb-imager-gui-ui --example review --features debug

## preview: preview-tui-review: Preview TUI review page.
.PHONY: preview-tui-review
preview-tui-review:
	$(CARGO_PATH) run -p bb-imager-tui-ui --example review

## preview: preview-gui-flash-fail: Preview GUI Flash Fail page.
.PHONY: preview-gui-flash-fail
preview-gui-flash-fail:
	$(_DIOXUS_CLI) serve -p bb-imager-gui-ui --example flash-fail --features debug

## preview: preview-tui-flash-fail: Preview TUI Flash Fail page.
.PHONY: preview-tui-flash-fail
preview-tui-flash-fail:
	$(CARGO_PATH) run -p bb-imager-tui-ui --example flash-fail

## preview: preview-gui-flash-success: Preview GUI Flash Success page.
.PHONY: preview-gui-flash-success
preview-gui-flash-success:
	$(_DIOXUS_CLI) serve -p bb-imager-gui-ui --example flash-success --features debug

## preview: preview-tui-flash-success: Preview TUI Flash Success page.
.PHONY: preview-tui-flash-success
preview-tui-flash-success:
	$(CARGO_PATH) run -p bb-imager-tui-ui --example flash-success

## preview: preview-gui-flash-cancel: Preview GUI Flash Cancel page.
.PHONY: preview-gui-flash-cancel
preview-gui-flash-cancel:
	$(_DIOXUS_CLI) serve -p bb-imager-gui-ui --example flash-cancel --features debug

## preview: preview-tui-flash-cancel: Preview TUI Flash Cancel page.
.PHONY: preview-tui-flash-cancel
preview-tui-flash-cancel:
	$(CARGO_PATH) run -p bb-imager-tui-ui --example flash-cancel

## preview: preview-gui-flashing: Preview GUI Flashing progress page.
.PHONY: preview-gui-flashing
preview-gui-flashing:
	$(_DIOXUS_CLI) serve -p bb-imager-gui-ui --example flashing --features debug

## preview: preview-tui-flashing: Preview TUI Flashing progress page.
.PHONY: preview-tui-flashing
preview-tui-flashing:
	$(CARGO_PATH) run -p bb-imager-tui-ui --example flashing

## preview: preview-gui-app-info: Preview GUI App options page.
.PHONY: preview-gui-app-info
preview-gui-app-info:
	$(_DIOXUS_CLI) serve -p bb-imager-gui-ui --example app-info --features debug

## preview: preview-gui-configuration-sysconfig: Preview GUI Configuration page for sysconf images.
.PHONY: preview-gui-configuration-sysconfig
preview-gui-configuration-sysconfig:
	$(_DIOXUS_CLI) serve -p bb-imager-gui-ui --example configuration-sysconfig --features debug

## preview: preview-gui-configuration-cloudinit: Preview GUI Configuration page for cloud-init images.
.PHONY: preview-gui-configuration-cloudinit
preview-gui-configuration-cloudinit:
	$(_DIOXUS_CLI) serve -p bb-imager-gui-ui --example configuration-cloudinit --features debug

## preview: preview-tui-configuration-sysconfig: Preview TUI Configuration page for sysconf images.
.PHONY: preview-tui-configuration-sysconfig
preview-tui-configuration-sysconfig:
	$(CARGO_PATH) run -p bb-imager-tui-ui --example configuration-sysconfig

## preview: preview-tui-configuration-cloudinit: Preview TUI Configuration page for cloud-init images.
.PHONY: preview-tui-configuration-cloudinit
preview-tui-configuration-cloudinit:
	$(CARGO_PATH) run -p bb-imager-tui-ui --example configuration-cloudinit

## preview: preview-gui-board-selection: Preview GUI Board selection page.
.PHONY: preview-gui-board-selection
preview-gui-board-selection:
	$(_DIOXUS_CLI) serve -p bb-imager-gui-ui --example board-selection --features debug

## preview: preview-tui-board-selection: Preview TUI Board selection page.
.PHONY: preview-tui-board-selection
preview-tui-board-selection:
	$(CARGO_PATH) run -p bb-imager-tui-ui --example board-selection

## preview: preview-gui-image-selection: Preview GUI OS image selection page.
.PHONY: preview-gui-image-selection
preview-gui-image-selection:
	$(_DIOXUS_CLI) serve -p bb-imager-gui-ui --example image-selection --features debug

## preview: preview-tui-image-selection: Preview TUI OS image selection page.
.PHONY: preview-tui-image-selection
preview-tui-image-selection:
	$(CARGO_PATH) run -p bb-imager-tui-ui --example image-selection

## preview: preview-gui-destination-selection: Preview GUI Destination selection page.
.PHONY: preview-gui-destination-selection
preview-gui-destination-selection:
	$(_DIOXUS_CLI) serve -p bb-imager-gui-ui --example destination-selection --features debug

## preview: preview-tui-destination-selection: Preview TUI Destination selection page.
.PHONY: preview-tui-destination-selection
preview-tui-destination-selection:
	$(CARGO_PATH) run -p bb-imager-tui-ui --example destination-selection

## preview: preview-gui-sandbox-notice: Preview GUI sandbox notice page.
.PHONY: preview-gui-sandbox-notice
preview-gui-sandbox-notice:
	$(_DIOXUS_CLI) serve -p bb-imager-gui-ui --example sandbox-notice --features debug

## preview: preview-gui-format-media-destination: Preview GUI format media destination page.
.PHONY: preview-gui-format-media-destination
preview-gui-format-media-destination:
	$(_DIOXUS_CLI) serve -p bb-imager-gui-ui --example format-media-destination --features debug

## preview: preview-gui-format-media-review: Preview GUI format media review page.
.PHONY: preview-gui-format-media-review
preview-gui-format-media-review:
	$(_DIOXUS_CLI) serve -p bb-imager-gui-ui --example format-media-review --features debug

## preview: preview-gui-format-media-progress: Preview GUI format media progress page.
.PHONY: preview-gui-format-media-progress
preview-gui-format-media-progress:
	$(_DIOXUS_CLI) serve -p bb-imager-gui-ui --example format-media-progress --features debug

## preview: preview-gui-format-media-success: Preview GUI format media success page.
.PHONY: preview-gui-format-media-success
preview-gui-format-media-success:
	$(_DIOXUS_CLI) serve -p bb-imager-gui-ui --example format-media-success --features debug

## preview: preview-gui-format-media-fail: Preview GUI format media fail page.
.PHONY: preview-gui-format-media-fail
preview-gui-format-media-fail:
	$(_DIOXUS_CLI) serve -p bb-imager-gui-ui --example format-media-fail --features debug

# Screenshots are taken from the bb-imager-gui-ui page examples, in their
# default state. KDE Plasma is assumed: Flathub wants window decorations in
# screenshots, which spectacle captures (GNOME/sway screenshots do not).
SCREENSHOT_DELAY ?= 3
SCREENSHOT_DIR ?= assets/screenshots
# Inside a toolbox/distrobox the tools usually only exist on the host.
_SCREENSHOT_HOST = $(if $(wildcard /run/.containerenv),flatpak-spawn --host)
SPECTACLE ?= $(if $(shell command -v spectacle),spectacle,$(_SCREENSHOT_HOST) spectacle)
CWEBP ?= $(if $(shell command -v cwebp),cwebp,$(_SCREENSHOT_HOST) cwebp)
_SCREENSHOT_BIN = target/debug/examples
# Kept inside the repo (not /tmp) so it is shared with the host when $(SPECTACLE) runs there.
_SCREENSHOT_TMP = target/screenshots

# $(1): bb-imager-gui-ui example name, $(2): output file name in $(SCREENSHOT_DIR)
define _screenshot
	@echo "Capturing $(1) -> $(SCREENSHOT_DIR)/$(2)"
	@tmp="$(abspath $(_SCREENSHOT_TMP))/$(1).png"; \
	$(_SCREENSHOT_BIN)/$(1) >/dev/null 2>&1 & pid=$$!; \
	trap 'kill $$pid 2>/dev/null; wait $$pid 2>/dev/null; rm -f "$$tmp"' EXIT; \
	sleep $(SCREENSHOT_DELAY); \
	kill -0 $$pid || { echo "error: $(1) exited early" >&2; exit 1; }; \
	$(SPECTACLE) --background --nonotify --activewindow --output "$$tmp" && \
	$(CWEBP) -quiet -lossless -z 9 "$$tmp" -o "$(abspath $(SCREENSHOT_DIR))/$(2)"
endef

.PHONY: _screenshot-deps
_screenshot-deps:
	@$(SPECTACLE) --version >/dev/null 2>&1 || { echo "error: '$(SPECTACLE)' not runnable (KDE Plasma required)" >&2; exit 1; }
	@$(CWEBP) -version >/dev/null 2>&1 || { echo "error: '$(CWEBP)' not runnable (install libwebp-tools / webp)" >&2; exit 1; }
	$(if $(findstring KDE,$(XDG_CURRENT_DESKTOP)),,$(warning Not a KDE Plasma session; window decorations may be missing))
	$(CARGO_PATH) build --locked -p bb-imager-gui-ui --examples
	mkdir -p $(_SCREENSHOT_TMP) $(SCREENSHOT_DIR)

## preview: screenshot-gui-<page>: Capture one GUI page screenshot (e.g. screenshot-gui-review). See screenshots-gui for the list.
.PHONY: screenshot-gui-board-selection
screenshot-gui-board-selection: _screenshot-deps
	$(call _screenshot,board-selection,1_board_selection.webp)

.PHONY: screenshot-gui-image-selection
screenshot-gui-image-selection: _screenshot-deps
	$(call _screenshot,image-selection,2_image_selection.webp)

.PHONY: screenshot-gui-destination-selection
screenshot-gui-destination-selection: _screenshot-deps
	$(call _screenshot,destination-selection,3_dest_selection.webp)

.PHONY: screenshot-gui-configuration-sysconfig
screenshot-gui-configuration-sysconfig: _screenshot-deps
	$(call _screenshot,configuration-sysconfig,4_customization.webp)

.PHONY: screenshot-gui-review
screenshot-gui-review: _screenshot-deps
	$(call _screenshot,review,5_review.webp)

.PHONY: screenshot-gui-flashing
screenshot-gui-flashing: _screenshot-deps
	$(call _screenshot,flashing,6_flashing.webp)

.PHONY: screenshot-gui-flash-success
screenshot-gui-flash-success: _screenshot-deps
	$(call _screenshot,flash-success,7_sucess.webp)

.PHONY: screenshot-gui-format-media-destination
screenshot-gui-format-media-destination: _screenshot-deps
	$(call _screenshot,format-media-destination,8_format_media_destination.webp)

.PHONY: screenshot-gui-format-media-review
screenshot-gui-format-media-review: _screenshot-deps
	$(call _screenshot,format-media-review,9_format_media_review.webp)

.PHONY: screenshot-gui-format-media-progress
screenshot-gui-format-media-progress: _screenshot-deps
	$(call _screenshot,format-media-progress,10_format_media_progress.webp)

.PHONY: screenshot-gui-format-media-success
screenshot-gui-format-media-success: _screenshot-deps
	$(call _screenshot,format-media-success,11_format_media_success.webp)

## preview: screenshots-gui: Capture all GUI screenshots into assets/screenshots (KDE Plasma + spectacle).
.PHONY: screenshots-gui
screenshots-gui: screenshot-gui-board-selection screenshot-gui-image-selection screenshot-gui-destination-selection \
	screenshot-gui-configuration-sysconfig screenshot-gui-review screenshot-gui-flashing screenshot-gui-flash-success \
	screenshot-gui-format-media-destination screenshot-gui-format-media-review screenshot-gui-format-media-progress \
	screenshot-gui-format-media-success

# spectacle grabs whichever window is focused, so pages must be captured one at a time.
.NOTPARALLEL: screenshots-gui

## housekeeping: semver-checks: Perform checks to ensure that semver is being followed in published packages.
.PHONY: semver-checks
semver-checks:
	$(MAKE) check-cli _check_gui_common _CARGO_CHECK="${CARGO_PATH} semver-checks" PB2_MSPM0=1 \
		_CARGO_CHECK_NON_WORKSPACE_FLAGS="--default-features" _RUST_ARGS_BASE=
