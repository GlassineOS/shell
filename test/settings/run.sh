#!/bin/sh
# (see test.sh) inside the glassine-settingstest container: /src = repo (ro), /out = results
set -u
P=/src
export PYTHONPATH=/ui/python      # GlassineOS/ui: glassine_ui (the voices, the drawing)
mkdir -p /out/fonts /out/shots
[ "$(ls /out/fonts | wc -l)" -ge 8 ] || sh $P/fonts/fetch-fonts.sh /out/fonts
mkdir -p /usr/share/fonts/glassine && cp /out/fonts/* /usr/share/fonts/glassine/ && fc-cache -f >/dev/null
cp -a $P/rootfs/usr/share/icons/glassine-mono /usr/share/icons/ && gtk-update-icon-cache -q -f /usr/share/icons/glassine-mono
S=$P/rootfs/usr/bin/glassine-settings
fail=0
# kind=drm (a PC, spec 016): no E-ink tab, and Settings opens on the first tab left
out=$(GLASSINE_DISPLAY_CONF=/t/display-drm.conf PYTHONPATH=$P/rootfs/usr/lib/glassine:/ui/python python3 -c 'import settings.pages as p; print(p.PANEL, p.FIRST, "eink" in [t[0] for t in p.TABS])' 2>&1)
[ "$out" = "False apps False" ] && echo "ok   kind=drm: no E-ink tab, opens on apps" || { echo "FAIL kind=drm tabs: $out"; fail=1; }
out=$(GLASSINE_DISPLAY_CONF=/nonexistent PYTHONPATH=$P/rootfs/usr/lib/glassine:/ui/python python3 -c 'import settings.pages as p; print(p.PANEL, p.FIRST)' 2>&1)
[ "$out" = "True eink" ] && echo "ok   no display.conf: the E-ink tab first" || { echo "FAIL default tabs: $out"; fail=1; }
# About > Model: the DMI product name on a PC, else the device tree's model, else a dash
printf 'Surface Go 3\n' > /tmp/dmi; printf 'Boox Note Air\0' > /tmp/dt; : > /tmp/none
out=$(PYTHONPATH=$P/rootfs/usr/lib/glassine:/ui/python python3 -c 'import settings.backend as b; print(b.machine_model("/tmp/dmi", "/tmp/dt"), "|", b.machine_model("/tmp/none", "/tmp/dt"), "|", b.machine_model("/tmp/none", "/tmp/none"))' 2>&1)
[ "$out" = "Surface Go 3 | Boox Note Air | –" ] && echo "ok   About model: DMI, then device tree, then a dash" || { echo "FAIL About model: $out"; fail=1; }
# the design's tiled windows: the panel 702x884, halves with a 2 px gap
# (land: the panel turned, below the bar; opt-in: WINS="... land")
size() { case $1 in full) echo 702x884 ;; column) echo 350x884 ;; row) echo 702x441 ;; quarter) echo 350x441 ;; land) echo 936x650 ;; lhalf) echo 462x650 ;; esac; }
for t in ${THEMES:-white editorial stationery scrapbook}; do
    for w in ${WINS:-full column row quarter}; do
        n=$t; [ $w = full ] || n=$t-$w
        for pg in ${PAGES:-wifi wifi-net wifi-new bt bt-dev bt-add sound light light-range eink render-apps apps origins app power keyboard kb-langs kb-words gestures appearance pen time time-zone time-city storage about admin-auth}; do
            extra=; [ "$pg" = wifi-new ] && extra="--pw kranich"; [ "$pg" = admin-auth ] && extra="--pw secret --auth-err"
            python3 $S --demo --render /out/shots/$n-$pg.png --page $pg --theme $t --size $(size $w) $extra 2>/out/err.txt || { echo "FAIL $n $pg"; cat /out/err.txt; fail=1; }
        done
    done
    # Screen size (spec 011): Appearance with a display of unknown size, its page not measured,
    # measured, on another display, typing, a refused number; every window
    for w in ${WINS:-full column row quarter}; do
        n=$t; [ $w = full ] || n=$t-$w
        for st in appearance:unknown appearance:elsewhere screen-size:unknown screen-size:set screen-size:elsewhere \
                  screen-size:set:5,2 screen-size:set:150:done; do
            pg=${st%%:*}; r=${st#*:}; scr=${r%%:*}; ppm=; done_=
            case $r in *:*) ppm=${r#*:}; case $ppm in *:done) ppm=${ppm%:done}; done_=--done ;; esac ;; esac
            f=/out/shots/$n-$pg-$scr${ppm:+-typed}${done_:+-refused}.png
            GLASSINE_DEMO_SCREEN=$scr python3 $S --demo --render $f --page $pg --theme $t --size $(size $w) \
                ${ppm:+--ppm $ppm} $done_ 2>/out/err.txt || { echo "FAIL $n $st"; cat /out/err.txt; fail=1; }
        done
    done
    # glassine-nm-agent's deep link (wifi-ask SSID [--eap]): a refused WPA2 password, an 802.1X login
    python3 $S --demo --render /out/shots/$t-wifi-ask.png --page wifi --ask "FRITZ!Box 7590 KL" --pw kranich --theme $t 2>/out/err.txt || { echo "FAIL $t wifi-ask"; cat /out/err.txt; fail=1; }
    python3 $S --demo --render /out/shots/$t-wifi-ask-eap.png --page wifi --ask eduroam --eap --user sample@example.org --pw x --theme $t 2>/out/err.txt || { echo "FAIL $t wifi-ask-eap"; cat /out/err.txt; fail=1; }
    # Pen (spec 023): each kind, the width at its ends, charcoal's softness and density, the nib's angles, every window
    # size, with the try-out area written in (--try: a made-up scribble drawn by the shared painter)
    for st in kind=pen,width=0.8 kind=pen,width=2 kind=brush,width=1.4 kind=brush,width=2 \
              kind=charcoal,width=1.4,soft=20,density=100 kind=charcoal,width=1.4,soft=80,density=60 kind=charcoal,width=2,soft=50,density=30 \
              kind=calligraphy,width=1.2,nib=20,angle=40 kind=calligraphy,width=1.8,nib=60,angle=120; do
        for w in full column quarter; do
            n=$t; [ $w = full ] || n=$t-$w
            python3 $S --demo --render /out/shots/$n-pen-$(echo $st | tr -d '=,').png --page pen --pen $st --try --theme $t --size $(size $w) 2>/out/err.txt || { echo "FAIL $n pen $st"; cat /out/err.txt; fail=1; }
        done
    done
    # About > System update (spec 021) in each state
    for st in available staged-soft staged-cold checking waiting failed short no-room packages not-started notify off none; do
        GLASSINE_DEMO_UPDATE=$st python3 $S --demo --render /out/shots/$t-about-update-$st.png --page about --theme $t 2>/out/err.txt || { echo "FAIL $t about update $st"; cat /out/err.txt; fail=1; }
    done
    # the design's per-app pages (6b Firefox ESR full, 6c KOReader in the left half)
    python3 $S --demo --render /out/shots/$t-column-app-koreader.png --page app --app KOReader --theme $t --size $(size column) 2>/out/err.txt || { echo "FAIL $t app KOReader"; cat /out/err.txt; fail=1; }
    python3 $S --demo --render /out/shots/$t-app-marble.png --page app --app Marble --theme $t 2>/out/err.txt || { echo "FAIL $t app Marble"; cat /out/err.txt; fail=1; }
    # per-app render profiles: GNOME Software on "GPU, short jobs", in the left half
    python3 $S --demo --render /out/shots/$t-column-app-software.png --page app --app Software --theme $t --size $(size column) 2>/out/err.txt || { echo "FAIL $t app Software"; cat /out/err.txt; fail=1; }
    # Content: the demo OpenMW is Moving, KOReader Pages
    python3 $S --demo --render /out/shots/$t-app-openmw.png --page "app#0" --app OpenMW --theme $t 2>/out/err.txt || { echo "FAIL $t app OpenMW"; cat /out/err.txt; fail=1; }
    python3 $S --demo --render /out/shots/$t-app-koreader-content.png --page "app#0" --app KOReader --theme $t 2>/out/err.txt || { echo "FAIL $t app KOReader content"; cat /out/err.txt; fail=1; }
    python3 $S --demo --render /out/shots/$t-app-koreader.png --page app --app KOReader --theme $t 2>/out/err.txt || { echo "FAIL $t app KOReader"; cat /out/err.txt; fail=1; }   # Uninstall
    python3 $S --demo --render /out/shots/$t-app-software.png --page app --app Software --theme $t 2>/out/err.txt || { echo "FAIL $t app Software"; cat /out/err.txt; fail=1; }   # a system app: no Uninstall
    # the choice lists (a gesture's action, the power key) and a
    # collapsed section's own page (the quarter window folds the e-ink page)
    python3 $S --demo --render /out/shots/$t-pick-g3Up.png --page gestures --pick g3Up --theme $t 2>/out/err.txt || { echo "FAIL $t pick g3Up"; cat /out/err.txt; fail=1; }
    python3 $S --demo --render /out/shots/$t-pick-g2Tap.png --page gestures --pick g2Tap --theme $t 2>/out/err.txt || { echo "FAIL $t pick g2Tap"; cat /out/err.txt; fail=1; }
    python3 $S --demo --render /out/shots/$t-pick-gEdgeTop.png --page gestures --pick gEdgeTop --theme $t 2>/out/err.txt || { echo "FAIL $t pick gEdgeTop"; cat /out/err.txt; fail=1; }
    python3 $S --demo --render /out/shots/$t-column-pick-pkey.png --page power --pick pkey --theme $t --size $(size column) 2>/out/err.txt || { echo "FAIL $t pick pkey"; cat /out/err.txt; fail=1; }
    python3 $S --demo --render /out/shots/$t-quarter-eink-1.png --page "eink#1" --theme $t --size $(size quarter) --markers /out/shots/$t-quarter-eink-1.json 2>/out/err.txt || { echo "FAIL $t eink#1"; cat /out/err.txt; fail=1; }
    # the sway session's keyboard shortcuts (keys.conf's "## " labels): the Keyboard page's section
    python3 $S --demo --render /out/shots/$t-keyboard-shortcuts.png --page "keyboard#4" --theme $t 2>/out/err.txt || { echo "FAIL $t keyboard#4"; cat /out/err.txt; fail=1; }
    # Keyboard > Typing (spec 006): its section; the Words page with nothing learned (no folder),
    # nothing to open folders (the path to copy), a file it can't read, without glassine-predict;
    # the erase and forget questions
    python3 $S --demo --render /out/shots/$t-keyboard-typing.png --page "keyboard#3" --theme $t 2>/out/err.txt || { echo "FAIL $t keyboard#3"; cat /out/err.txt; fail=1; }
    for k in empty no-opener unreadable missing; do
        GLASSINE_DEMO_KB=$k python3 $S --demo --render /out/shots/$t-kb-words-$k.png --page kb-words --theme $t 2>/out/err.txt || { echo "FAIL $t kb-words $k"; cat /out/err.txt; fail=1; }
    done
    # the keyboard layout's language without a dictionary (only English installed, the layout German):
    # the Languages page offers it first, the Keyboard page has a note with Install; every window size
    for w in full column row quarter; do
        n=$t; [ $w = full ] || n=$t-$w
        for pg in kb-langs keyboard; do
            GLASSINE_DEMO_KB=layout-missing python3 $S --demo --render /out/shots/$n-$pg-layout-missing.png --page $pg --theme $t --size $(size $w) 2>/out/err.txt || { echo "FAIL $n $pg layout-missing"; cat /out/err.txt; fail=1; }
        done
    done
    GLASSINE_DEMO_KB=missing python3 $S --demo --render /out/shots/$t-keyboard-missing.png --page "keyboard#3" --theme $t 2>/out/err.txt || { echo "FAIL $t keyboard missing"; cat /out/err.txt; fail=1; }
    python3 $S --demo --render /out/shots/$t-sheet-erase-learned.png --page keyboard --theme $t --sheet erase-learned 2>/out/err.txt || { echo "FAIL $t sheet erase-learned"; cat /out/err.txt; fail=1; }
    python3 $S --demo --render /out/shots/$t-sheet-forget-words.png --page kb-words --theme $t --sheet forget-words 2>/out/err.txt || { echo "FAIL $t sheet forget-words"; cat /out/err.txt; fail=1; }
    # Power & sleep (spec 007): Hibernate after at a value set by hand, in the left half; without hibernation
    GLASSINE_DEMO_HIB=90 python3 $S --demo --render /out/shots/$t-column-power-hib-90.png --page "power#3" --theme $t --size $(size column) 2>/out/err.txt || { echo "FAIL $t power hib 90"; cat /out/err.txt; fail=1; }
    python3 $S --demo --render /out/shots/$t-power-timers.png --page "power#3" --theme $t 2>/out/err.txt || { echo "FAIL $t power#3"; cat /out/err.txt; fail=1; }
    GLASSINE_DEMO_HIB=off python3 $S --demo --render /out/shots/$t-power-no-hib.png --page "power#3" --theme $t 2>/out/err.txt || { echo "FAIL $t power no hib"; cat /out/err.txt; fail=1; }
    # the e-ink page with another dither pattern: its pattern row
    GLASSINE_DEMO_DOTS=bayer python3 $S --demo --render /out/shots/$t-eink-dots.png --page "eink#1" --theme $t 2>/out/err.txt || { echo "FAIL $t eink-dots"; cat /out/err.txt; fail=1; }
    # an app's own dither pattern (the demo's Stellarium: dizzy)
    GLASSINE_DEMO_DOTS=blue python3 $S --demo --render /out/shots/$t-app-dots.png --page "app#0" --app Stellarium --theme $t 2>/out/err.txt || { echo "FAIL $t app-dots"; cat /out/err.txt; fail=1; }
    GLASSINE_DEMO_DOTS=blue python3 $S --demo --render /out/shots/$t-column-app-dots.png --page "app#0" --app Stellarium --theme $t --size $(size column) 2>/out/err.txt || { echo "FAIL $t column app-dots"; cat /out/err.txt; fail=1; }
    # Apps > Packages, the design's pkPreset states (PKS= to choose)
    for pk in ${PKS:-home kb uninstall-KOReader uninstall-Calendar uninstall-Transit uninstall-Gnumeric uninstall-done-Calendar search search-lib detail detail-installed ack install install-p2 remove progress ok notes error output changes upd-never upd-list upd-none}; do
        python3 $S --demo --render /out/shots/$t-pk-$pk.png --page apps --pk $pk --theme $t 2>/out/err.txt || { echo "FAIL $t pk $pk"; cat /out/err.txt; fail=1; }
    done
    python3 $S --demo --render /out/shots/$t-column-pk-search.png --page apps --pk search --theme $t --size $(size column) 2>/out/err.txt || { echo "FAIL $t column pk search"; cat /out/err.txt; fail=1; }
    python3 $S --demo --render /out/shots/$t-column-pk-install.png --page apps --pk install --theme $t --size $(size column) 2>/out/err.txt || { echo "FAIL $t column pk install"; cat /out/err.txt; fail=1; }
    # Accounts (spec 014), the boards' states from the stand-in account service (ACCS= to choose): every state
    # in the panel, the main ones in each tiled and turned window (the keyboard open in the typing ones)
    for w in full column row quarter land lhalf; do
        n=$t; [ $w = full ] || n=$t-$w
        some="two every nc-typing dav-typing refused cert browser-link choose leaves remove account-signin account-first versions import"
        [ $w = full ] || [ -n "${ACCS:-}" ] || ACCW=$some
        for ac in ${ACCW:-${ACCS:-none two every removed kind nc nc-typing exists dav dav-typing dav-addr-typing notfound refused http finding other-host cert browser browser-link browser-timeout browser-none choose leaves leaves-copy adding failed password remove remove-waiting turn-off versions refused-list waiting-list import import-done import-bad account-synced account-first0 account-first account-syncing account-waiting account-paused account-signin account-unreach account-cert account-notkept account-two account-appdata}}; do
            python3 $S --demo --render /out/shots/$n-acc-$ac.png --page accounts --acc $ac --theme $t --size $(size $w) 2>/out/err.txt || { echo "FAIL $n acc $ac"; cat /out/err.txt; fail=1; }
        done
        ACCW=
    done
    for sp in forget-net:wifi-net pair:bt-add error:wifi pkg-error:apps; do
        sh=${sp%%:*}; pg=${sp#*:}
        python3 $S --demo --render /out/shots/$t-sheet-$sh.png --page $pg --theme $t --sheet $sh 2>/out/err.txt || { echo "FAIL $t sheet $sh"; cat /out/err.txt; fail=1; }
    done
done
# keys.conf's labels parse: every "## " line gives one entry (none lost to a stray line)
n=$(cd $P/rootfs/usr/lib/glassine && python3 -c 'from settings.backend import sway_shortcuts; print(len(sway_shortcuts()))')
want=$(grep -c '^## ' $P/rootfs/usr/share/glassine/sway/keys.conf)
[ "$n" = "$want" ] && [ "$n" -ge 15 ] && echo "ok   keyboard shortcuts: $n from keys.conf" || { echo "FAIL keyboard shortcuts: $n parsed, $want labels"; fail=1; }
python3 /t/tab.py $P || fail=1
timeout -s KILL 60 python3 /t/letters.py $P 2>/out/err.txt || { fail=1; tail -20 /out/err.txt; }
python3 /t/files.py $P || fail=1
python3 /t/pen.py $P || fail=1
python3 /t/homeconf.py $P || fail=1
python3 /t/outputs.py $P || fail=1
TMPDIR=/tmp python3 /t/power.py $P || fail=1
TMPDIR=/tmp python3 /t/kb_letters.py $P || fail=1
# a font by the name of Autograph, for what the person's font does (spec 022)
python3 /t/standin_font.py "$(fc-match -f '%{file}' 'DejaVu Serif')" /tmp/standin.ttf || fail=1
sh /t/theme_apply.sh $P /tmp/standin.ttf || fail=1
for k in eink paper; do GLASSINE_UI_SCHEME=$k python3 /t/look.py $P /tmp/standin.ttf /out/shots || fail=1; done
python3 /t/sizes.py $P /out || fail=1
python3 /t/accounts.py $P || fail=1
python3 /t/fpupdates.py $P || fail=1
python3 /t/sysupdates.py $P || fail=1
python3 /t/updnotice.py $P || fail=1
# the windows drawn by GTK on their own X server (xvfb-run waits forever in a container without init)
Xvfb :91 -screen 0 1872x1872x24 -nolisten tcp >/dev/null 2>&1 &
xv=$!
for i in $(seq 50); do [ -e /tmp/.X11-unix/X91 ] && break; sleep 0.2; done
DISPLAY=:91 GDK_BACKEND=x11 GDK_SCALE=2 GDK_DPI_SCALE=1.5 GSK_RENDERER=cairo timeout -s KILL 300 python3 /t/dpi.py $P 2>/out/err.txt || { fail=1; cat /out/err.txt; }
DISPLAY=:91 GDK_BACKEND=x11 GDK_SCALE=2 GDK_DPI_SCALE=1.5 timeout -s KILL 300 python3 /t/dpi_setup.py $P 2>/out/err.txt || { fail=1; cat /out/err.txt; }
DISPLAY=:91 GDK_BACKEND=x11 GSK_RENDERER=cairo timeout -s KILL 120 python3 /t/accounts_im.py $P 2>/out/err.txt || { fail=1; cat /out/err.txt; }
DISPLAY=:91 GDK_BACKEND=x11 GSK_RENDERER=cairo timeout -s KILL 120 python3 /t/pentray.py $P 2>/out/err.txt || { fail=1; cat /out/err.txt; }
kill $xv 2>/dev/null
# Settings on a fractional output scale (spec 024): a headless sway, the window drawn on the output's own pixels
mkdir -p /tmp/xdg && chmod 700 /tmp/xdg
frac() {        # frac MODE SCALE [report]; fractional.py takes REPO SHOT MODE SCALE
    printf 'output HEADLESS-1 mode %s scale %s\n' "$1" "$2" > /tmp/sway.conf
    rm -f /tmp/xdg/wayland-1 /tmp/xdg/wayland-1.lock
    XDG_RUNTIME_DIR=/tmp/xdg WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman sway -c /tmp/sway.conf >/tmp/sway.log 2>&1 &
    sw=$!
    for i in $(seq 50); do [ -e /tmp/xdg/wayland-1 ] && break; sleep 0.2; done
    XDG_RUNTIME_DIR=/tmp/xdg WAYLAND_DISPLAY=wayland-1 GDK_BACKEND=wayland GSK_RENDERER=cairo timeout -s KILL 180 python3 /t/fractional.py $P /out/fractional-$2.png "$1" "$2" ${3:-} 2>/out/err.txt || { fail=1; cat /out/err.txt; tail -5 /tmp/sway.log; }
    kill $sw 2>/dev/null; wait $sw 2>/dev/null
}
frac 1872x1400 1.6
frac 1872x1404 1.608333 report
# Settings opened on the page Home asks for (glassine-shell launch org.glassine.Settings new updates)
for t in ${THEMES:-white}; do
    python3 $S --demo --render /out/shots/$t-start-updates.png --page pkg-updates --theme $t 2>/out/err.txt || { echo "FAIL $t pkg-updates"; cat /out/err.txt; fail=1; }
done
echo "renders: $(ls /out/shots | wc -l)"
exit $fail
