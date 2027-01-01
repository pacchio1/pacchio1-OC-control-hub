#!/usr/bin/env bash
# Installa il routing separatamente da agenti, plugin e credenziali di OpenCode.
set -euo pipefail
cd "$(dirname "$0")"
root="${XDG_CONFIG_HOME:-$HOME/.config}/opencode"
config="$root/opencode.jsonc"
dir="$root/routing"
cli="$HOME/.local/bin/oc-tier"
mkdir -p "$root" "$(dirname "$cli")"
if [[ -e "$cli" && ! -L "$cli" ]]; then
    echo "Esiste già $cli, installazione annullata" >&2
    exit 1
fi
if [[ -L "$dir" && ! -d "$dir" || -L "$config" && ! -f "$config" ]]; then
    echo "Collegamento OpenCode interrotto" >&2
    exit 1
fi
stage=$(mktemp -d "$root/.oc-router.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
if [[ -L "$config" ]]; then
    # Il toggle deve modificare soltanto la copia locale, mai i DotFiles.
    install -m 600 "$config" "$stage/config"
    mv -T "$stage/config" "$config"
elif [[ ! -e "$config" ]]; then
    printf '{\n}\n' > "$config"
fi
if [[ -L "$dir" ]]; then
    cp -a "$dir/." "$stage/routing"
    mv -T "$dir" "$stage/previous"
    mv -T "$stage/routing" "$dir" || { mv -T "$stage/previous" "$dir"; exit 1; }
fi
mkdir -p "$dir"
for tier in opencode openrouter free; do
    mkdir -p "$dir/$tier"
    for slot in routing/"$tier"/*; do
        dest="$dir/$tier/${slot##*/}"
        if [[ ! -e "$dest" ]]; then install -m 600 "$slot" "$dest"; fi
    done
done
if [[ ! -L "$dir/active" ]]; then ln -s opencode "$dir/active"; fi
ln -sfnT "$PWD/scripts/oc-tier" "$cli"
"$cli" status
