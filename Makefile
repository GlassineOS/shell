# glassine-shell: the bar, overview, divider mode, quick settings
# glassine-swayd: the window model over sway's IPC
# glassine-bgprio: hidden apps deprioritized, frozen and paged out
# glassine-zpark: one parked app's zram slots to disk (glassine-zram park)
# glassine-sleep-pill: the sleep overlay the panel daemon draws over the last page
# libglassine-ink.so: the GTK 3 module that announces GTK apps' pen canvases
# glassine-rotd: screen autorotate from the accelerometer
# glassine-screen-picture: the picture of the screen (spec 010), for the hibernate step
# settings: Settings, the first-run setup and their helpers (rust/), into rust/target/release
# glassine-predict: the on-screen keyboard's word predictor and the learned words command
S = src
OUT ?= .
CFLAGS ?= -O2 -Wall

all: $(OUT)/glassine-shell $(OUT)/glassine-swayd $(OUT)/glassine-bgprio $(OUT)/glassine-zpark \
	$(OUT)/glassine-sleep-pill $(OUT)/libglassine-ink.so $(OUT)/glassine-rotd $(OUT)/glassine-predict \
	$(OUT)/glassine-screen-picture

$(OUT)/glassine-shell: $(wildcard $(S)/glassine-shell*) $(S)/glassine-pill.h $(S)/wayland/sway-ipc.c $(S)/wayland/swayd-size.c $(S)/wayland/swayd-size.h $(S)/wayland/build-shell.sh
	sh $(S)/wayland/build-shell.sh $(S) $@

$(OUT)/glassine-swayd: $(S)/glassine-swayd.c $(S)/glassine-popupd.h $(S)/wayland/swayd-handles.c $(S)/wayland/swayd-handles.h $(S)/wayland/swayd-size.c $(S)/wayland/swayd-size.h $(S)/wayland/sway-ipc.c $(S)/wayland/build-swayd.sh
	sh $(S)/wayland/build-swayd.sh $(S) $@

# needs json-c-dev
$(OUT)/glassine-bgprio: $(S)/glassine-bgprio.c $(S)/wayland/sway-ipc.c $(S)/wayland/sway-ipc.h
	$(CC) $(CFLAGS) -o $@ $(S)/glassine-bgprio.c $(S)/wayland/sway-ipc.c `pkg-config --cflags --libs json-c` -lpthread

$(OUT)/glassine-zpark: $(S)/glassine-zpark.c
	$(CC) $(CFLAGS) -o $@ $(S)/glassine-zpark.c

$(OUT)/glassine-rotd: $(S)/glassine-rotd.c
	$(CC) $(CFLAGS) -o $@ $(S)/glassine-rotd.c -lm

$(OUT)/glassine-predict: $(S)/glassine-predict.c $(S)/predict/store.c $(S)/predict/store.h $(S)/predict/text.h $(S)/predict/gpm.h $(S)/predict/judge.c $(S)/predict/judge.h
	$(CC) $(CFLAGS) -o $@ $(S)/glassine-predict.c $(S)/predict/store.c $(S)/predict/judge.c -lm

# not in `all`, which needs no cargo; needs GlassineOS/ui; CARGOFLAGS=--frozen after a cargo fetch builds without a network
SETTINGS = glassine-settings glassine-nm-agent glassine-update-notice glassine-checkpass glassine-setup-apply
settings:
	cd rust && cargo build --release --locked $(CARGOFLAGS)

# the interface's texts in other languages (po/, specs/028-languages), for all programs here
install-catalogues:
	python3 tools/i18n compile $(DESTDIR)/usr/share/locale

# into $(DESTDIR), beside rootfs/: the setup is Settings by its second name
install-settings: install-catalogues
	for p in $(SETTINGS); do \
		case $$p in glassine-checkpass|glassine-setup-apply) d=sbin ;; *) d=bin ;; esac; \
		install -Dm755 rust/target/release/$$p $(DESTDIR)/usr/$$d/$$p || exit 1; \
	done
	ln -sf glassine-settings $(DESTDIR)/usr/bin/glassine-setup

# The base models (docs/predictor.md): downloads pinned sources (180 MB for en, 510 MB for de),
# builds in Docker, writes predict-models/LANG.gpm and its licence. Not part of all or check.
PREDICT_LANGS ?= en de
predict-model:
	for l in $(PREDICT_LANGS); do sh tools/predict-model/build.sh $$l || exit 1; done

# The judge models of the rerank request (docs/predictor.md, Judge models): the Tatoeba
# sentences of each language, built in Docker to judge-models/LANG.gjm.
judge-model:
	for l in $(PREDICT_LANGS); do sh tools/judge-model/build.sh $$l || exit 1; done

# needs GlassineOS/ui (pkg-config glassine-ui) and pango-dev
$(OUT)/glassine-sleep-pill: $(S)/glassine-sleep-pill.c $(S)/glassine-pill.h $(S)/wayland/swayd-size.c $(S)/wayland/swayd-size.h
	$(CC) $(CFLAGS) -o $@ $(S)/glassine-sleep-pill.c $(S)/wayland/swayd-size.c `pkg-config --cflags --libs glassine-ui pangocairo` -lm

# needs wayland-dev; the protocol is the copy in wayland/protocols
$(OUT)/glassine-screen-picture: $(S)/glassine-screen-picture.c $(S)/wayland/build-picture.sh
	sh $(S)/wayland/build-picture.sh $(S) $@

# needs gtk+3.0-dev and wayland-dev; the protocol is the copy in wayland/protocols
$(OUT)/libglassine-ink.so: $(S)/wayland/glassine-ink-gtk.c $(S)/wayland/protocols/glassine-ink-v1.xml $(S)/wayland/build-ink.sh
	sh $(S)/wayland/build-ink.sh $(S) $@

# The tests build what they need in their own containers. First: the GTK themes and the
# keyboard looks in rootfs/ are GlassineOS/ui's (tools/gen-apps; test/ui.sh finds ui).
check:
	python3 "$$(sh test/ui.sh)/tools/gen-apps" --check rootfs
	python3 "$$(sh test/ui.sh)/tools/gen-rules" --check rootfs
	sh test/sleep-pill/test.sh
	sh test/shutdown-screen/test.sh
	sh test/sleep-picture/test.sh
	sh test/ink/test.sh
	sh test/swayd/test.sh
	sh test/shell/test.sh
	sh test/size/test.sh
	sh test/e2e/test.sh
	sh test/settings/test.sh
	sh test/migrate/test.sh
	sh test/health/test.sh
	sh test/session-display/test.sh
	sh test/keyring/test.sh
	sh test/session-dispatch/run.sh
	sh test/session-nosetup/run.sh
	sh test/session-gpu-reset/run.sh
	sh test/bgprio/test.sh
	sh test/pkgindex/test.sh
	sh test/when-there/run.sh
	sh test/zram/test.sh
	sh test/osk/test.sh
	sh test/osk/restart.sh
	sh test/rotd/test.sh
	sh test/predict/test.sh

clean:
	rm -f $(OUT)/glassine-shell $(OUT)/glassine-swayd $(OUT)/glassine-bgprio $(OUT)/glassine-zpark \
		$(OUT)/glassine-sleep-pill $(OUT)/libglassine-ink.so $(OUT)/glassine-rotd $(OUT)/glassine-predict \
		$(OUT)/glassine-screen-picture

.PHONY: all settings install-settings install-catalogues check clean predict-model judge-model
