#!/usr/bin/env bash
set -e

MOVIE="/home/daya/Videos/Movies/Deadpool.and.Wolverine.2024.1080p.AMZN.WEBRip.1400MB.DD5.1.x264-GalaxyRG[TGx]/Deadpool.and.Wolverine.2024.1080p.AMZN.WEBRip.1400MB.DD5.1.x264-GalaxyRG.mkv"

cleanup() {
    kill 0 2>/dev/null || true
    rm -f /tmp/mpv1.sock /tmp/mpv2.sock
}
trap cleanup EXIT

rm -f /tmp/mpv1.sock /tmp/mpv2.sock

cargo build

# 1. Start both mpv instances with audio enabled
mpv --no-config --hwdec=no --input-ipc-server=/tmp/mpv1.sock --title="HOST MPV" "$MOVIE" &
mpv --no-config --hwdec=no --input-ipc-server=/tmp/mpv2.sock --title="GUEST MPV" "$MOVIE" &

while [ ! -S /tmp/mpv1.sock ] || [ ! -S /tmp/mpv2.sock ]; do
    sleep 0.2
done
sleep 0.5

# 2. Start host and passively check kernel socket table until :7878 is LISTENING
./target/debug/syncplay host /tmp/mpv1.sock 127.0.0.1:7878 &
while ! ss -ltn | grep -q ":7878 "; do
    sleep 0.1
done

# 3. Connect the real guest
./target/debug/syncplay guest /tmp/mpv2.sock ws://127.0.0.1:7878 &

wait
