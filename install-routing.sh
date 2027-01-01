#!/usr/bin/env bash
# Installa il routing separatamente da agenti, plugin e credenziali di OpenCode.
set -euo pipefail
if [[ ${1:-} == --ui ]]; then
    shift
    # La UI passa i profili incorporati e non installa il comando oc-tier.
    ui=true
else
    ui=false
    cd "$(dirname "$0")"
fi
root="${XDG_CONFIG_HOME:-$HOME/.config}/opencode"
config="$root/opencode.jsonc"
dir="$root/routing"
cli="$HOME/.local/bin/oc-tier"
mkdir -p "$root"
if ! $ui && [[ -e "$cli" && ! -L "$cli" ]]; then
    echo "Esiste già $cli, installazione annullata" >&2
    exit 1
fi
if [[ -L "$dir" && ! -d "$dir" || -L "$config" && ! -f "$config" ]]; then
    echo "Collegamento OpenCode interrotto" >&2
    exit 1
fi
stage=$(mktemp -d "$root/.oc-router.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
if $ui && [[ -L "$dir" || -L "$config" ]]; then
    echo "Configurazione OpenCode collegata ai DotFiles. Esegui install-routing.sh per migrarla." >&2
    exit 1
fi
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
source_dir=routing
if $ui; then
    source_dir="$stage/profiles"
    for profile in "$@"; do
        path=${profile%%=*}
        [[ $path =~ ^(opencode|openrouter|free)/[a-z-]+$ ]] || exit 1
        mkdir -p "$source_dir/${path%/*}"
        printf '%s' "${profile#*=}" > "$source_dir/$path"
    done
fi
for tier in opencode openrouter free; do
    mkdir -p "$dir/$tier"
    for slot in "$source_dir/$tier"/*; do
        dest="$dir/$tier/${slot##*/}"
        if [[ ! -e "$dest" && ! -L "$dest" ]]; then
            install -m 600 "$slot" "$stage/$tier-${slot##*/}"
            ln "$stage/$tier-${slot##*/}" "$dest" || [[ -f "$dest" ]]
        fi
    done
done
if [[ ! -L "$dir/active" ]]; then ln -s opencode "$dir/active" || [[ -L "$dir/active" ]]; fi
if $ui; then exit 0; fi
mkdir -p "$(dirname "$cli")"
ln -sfnT "$PWD/scripts/oc-tier" "$cli"
"$cli" status
