#!/usr/bin/env bash
# Compatibilità per chi vuole collegare oc-tier al checkout locale.
# L'app distribuita include la gestione dei profili e del comando.
set -euo pipefail
cd "$(dirname "$0")"
root="${XDG_CONFIG_HOME:-$HOME/.config}/opencode"
config="$root/opencode.jsonc"
dir="$root/routing"
cli="$HOME/.local/bin/oc-tier"
mkdir -p "$root"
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
    printf '{\n}\n' > "$stage/config"
    chmod 600 "$stage/config"
    ln "$stage/config" "$config" || [[ -f "$config" ]]
fi
if [[ -L "$dir" ]]; then
    cp -a "$dir/." "$stage/routing"
    mv -T "$dir" "$stage/previous"
    mv -T "$stage/routing" "$dir" || { mv -T "$stage/previous" "$dir"; exit 1; }
fi
for tier in opencode openrouter free; do
    mkdir -p "$dir/$tier"
    for slot in "routing/$tier"/*; do
        dest="$dir/$tier/${slot##*/}"
        if [[ ! -e "$dest" && ! -L "$dest" ]]; then
            install -m 600 "$slot" "$stage/$tier-${slot##*/}"
            ln "$stage/$tier-${slot##*/}" "$dest" || [[ -f "$dest" ]]
        fi
    done
done
if [[ ! -L "$dir/active" ]]; then ln -s opencode "$dir/active" || [[ -L "$dir/active" ]]; fi
mkdir -p "$(dirname "$cli")"
ln -sfnT "$PWD/scripts/oc-tier" "$cli"
"$cli" status
