ACT_IMAGE := catthehacker/ubuntu:act-latest
ARTIFACTS := dist/artifacts

DEPLOY_DIR := /mnt/d/tmp/jtb
VERSION ?= 0.0.0

CACHE_LABELS := --label local.repo=non7top/justthebar --label local.lifecycle=cache
# Same form CI uses for a build that is not a release: manifest version plus the short commit.
BUILD_VERSION = $(shell jq -r '."."' .release-please-manifest.json)+$(shell git rev-parse --short=7 HEAD)

.PHONY: build deploy deploy-local fmt fmt-image installer installer-image release-build winbuild-image
build:
	act pull_request -W .github/workflows/build.yml -P ubuntu-latest=$(ACT_IMAGE) --artifact-server-path $(ARTIFACTS)

winbuild-image:
	docker build -q -t jtb-winbuild -f tools/winbuild.Dockerfile tools

# Builds dist/prybar.exe and dist/prybar_hook.dll from the committed or working tree, like the CI build
# step but without act. The cargo registry and build output live in named cache volumes between runs.
release-build: winbuild-image
	docker volume create $(CACHE_LABELS) --label local.purpose="cargo registry for jtb-winbuild" justthebar_cargo-cache
	docker volume create $(CACHE_LABELS) --label local.purpose="cargo build output for jtb-winbuild" justthebar_target-cache
	docker volume create $(CACHE_LABELS) --label local.purpose="compiler cache for jtb-winbuild" justthebar_sccache-cache
	mkdir -p dist
	docker run --rm --name justthebar-winbuild --label local.repo=non7top/justthebar --label local.purpose="windows-gnu release build" --label local.lifecycle=disposable --user "$$(id -u):$$(id -g)" -v "$(CURDIR)":/w:ro -v "$(CURDIR)/dist":/out -v justthebar_cargo-cache:/cache/cargo -v justthebar_target-cache:/cache/target -v justthebar_sccache-cache:/cache/sccache -w /w -e CARGO_HOME=/cache/cargo -e CARGO_TARGET_DIR=/cache/target -e RELEASE_VERSION="$(BUILD_VERSION)" jtb-winbuild sh -c "cargo build --locked --release --target x86_64-pc-windows-gnu && cp /cache/target/x86_64-pc-windows-gnu/release/prybar.exe /cache/target/x86_64-pc-windows-gnu/release/prybar_hook.dll /out/"

# Like deploy, for the exe and DLL that release-build made; the scripts and prybar.json in DEPLOY_DIR stay as they are.
deploy-local: release-build
	mkdir -p $(DEPLOY_DIR)
	cp dist/prybar.exe $(DEPLOY_DIR)/ 2>/dev/null || (mv -f $(DEPLOY_DIR)/prybar.exe $(DEPLOY_DIR)/prybar.exe.old.$$ && cp dist/prybar.exe $(DEPLOY_DIR)/)
	cp dist/prybar_hook.dll $(DEPLOY_DIR)/ 2>/dev/null || (mv -f $(DEPLOY_DIR)/prybar_hook.dll $(DEPLOY_DIR)/prybar_hook.dll.old.$$ && cp dist/prybar_hook.dll $(DEPLOY_DIR)/)

# Formats the workspace in a throwaway container, as the invoking user.
fmt-image:
	docker build -q -t jtb-fmt -f tools/fmt.Dockerfile tools

fmt: fmt-image
	docker run --rm --user "$$(id -u):$$(id -g)" -v "$(CURDIR)":/w -w /w jtb-fmt cargo fmt --all

installer-image:
	docker build -q -t jtb-nsis -f tools/nsis.Dockerfile tools

# Builds dist/prybar-$(VERSION)-setup.exe from the exe and DLL that make deploy unzipped into dist.
installer: installer-image
	docker run --rm --user "$$(id -u):$$(id -g)" -e PROVENANCE_REPO -v "$(CURDIR)":/w -w /w jtb-nsis installer/build.sh $(VERSION) dist dist/prybar-$(VERSION)-setup.exe

# Copies the built exe and hook DLL to D:\tmp\jtb; it is launched by hand on Windows.
deploy:
	unzip -o $(ARTIFACTS)/*/prybar/prybar.zip -d dist
	mkdir -p $(DEPLOY_DIR)
	rm -f $(DEPLOY_DIR)/*.cmd
	rm -f $(DEPLOY_DIR)/*.old* 2>/dev/null || true
	cp dist/prybar.exe $(DEPLOY_DIR)/ 2>/dev/null || (mv -f $(DEPLOY_DIR)/prybar.exe $(DEPLOY_DIR)/prybar.exe.old.$$ && cp dist/prybar.exe $(DEPLOY_DIR)/)
	cp dist/prybar_hook.dll $(DEPLOY_DIR)/ 2>/dev/null || (mv -f $(DEPLOY_DIR)/prybar_hook.dll $(DEPLOY_DIR)/prybar_hook.dll.old.$$ && cp dist/prybar_hook.dll $(DEPLOY_DIR)/)
	cp scripts/*.cmd scripts/prybar.json $(DEPLOY_DIR)/
