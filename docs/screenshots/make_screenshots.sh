#!/bin/sh
# Regenerates the README screenshots in demo mode on a virtual X display (Xvfb), so the
# real desktop is never touched. Run from the repository root:
#   docker run --rm -v "$PWD:/src:ro" -v "$PWD/docs/screenshots:/out" rust:latest sh /src/docs/screenshots/make_screenshots.sh
set -e
apt-get update -qq >/dev/null
apt-get install -y -qq libxkbcommon-dev libgl1-mesa-dev libwayland-dev libx11-dev libfontconfig1-dev \
  xvfb xdotool imagemagick libgl1-mesa-dri libxkbcommon-x11-0 libxcursor1 libxrandr2 libxi6 >/dev/null 2>&1
mkdir /w && cd /src && tar cf - --exclude=./target . | tar xf - -C /w && cd /w
cargo build -q --release
Xvfb :99 -screen 0 1000x680x24 >/dev/null 2>&1 &
export DISPLAY=:99 HOME=/home/usuario WINIT_UNIX_BACKEND=x11
unset WAYLAND_DISPLAY
mkdir -p $HOME/Documents
sleep 2
shoot() { # lang prefix: tab x positions differ little; click by x
  LANG=$1 LC_ALL=$1 ./target/release/numa-monitor --demo &
  pid=$!
  sleep 45
  xdotool mousemove 500 600
  for spec in $2; do
    name=${spec%%:*}; x=${spec#*:}
    xdotool mousemove $x 115 click 1; sleep 2; xdotool mousemove 990 660; sleep 1
    import -window root /out/$name.png
  done
  kill $pid; sleep 2
}
shoot es_AR.UTF-8 "resumen:42 historial:118 topologia:195 memoria:273 estadisticas:377"
shoot en_US.UTF-8 "summary-en:42 topology-en:180 memory-en:250"
ls -la /out
