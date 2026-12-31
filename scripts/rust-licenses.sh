#!/usr/bin/env bash
# Печатает список библиотек Rust, вошедших в программу, и тексты их лицензий.
#   rust-licenses.sh ПАПКА_С_CARGO_TOML
# Лицензии MIT, Apache и BSD требуют прикладывать их текст к готовой программе.
set -euo pipefail
cd "$1"
CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}"

echo "Библиотеки Rust внутри sp-daemon и тексты их лицензий."
cargo tree --offline --locked -e normal --prefix none --format '{p}|{l}' \
  | sed 's/ (\*)$//' | grep -v '^sp-' | sort -u | while IFS='|' read -r name license; do
    [ -n "$name" ] || continue
    name="${name%% (*}"
    folder="$(echo "$CARGO_HOME"/registry/src/*/"${name/ v/-}")"
    files="$(find "$folder" -maxdepth 1 -type f | grep -iE '/(licen[cs]e|copying|unlicense|notice|copyright)[^/]*$' | sort)"
    [ -n "$files" ] || { echo "нет текста лицензии: $name" >&2; exit 1; }
    printf '\n\n======== %s (%s)\n' "$name" "$license"
    while read -r file; do printf '\n---- %s\n\n' "${file##*/}"; cat "$file"; done <<< "$files"
  done
