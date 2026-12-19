#!/bin/sh
set -eu
cd "$(dirname "$0")"
: "${DEPS:?Set DEPS to the absolute directory containing pp and snd}"
out=../../.generated/polyphone-build
emcmake cmake -S . -B "$out" -DDEPS="$DEPS" -DCMAKE_POLICY_VERSION_MINIMUM=3.10 -DCMAKE_BUILD_TYPE=Release
cmake --build "$out" --target engine -j6
cp "$out/engine.mjs" ../engine.mjs
