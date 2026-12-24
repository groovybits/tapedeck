#!/bin/sh
# SPDX-License-Identifier: MIT
# The pinned standalone binary reads root credentials from its environment.
set +x
set -eu
export LC_ALL=C

invalid() {
    printf '%s\n' "Supply a readable, nonempty, single-line secret at $1." >&2
    exit 1
}

secret() {
    [ -f "$1" ] && [ -r "$1" ] || invalid "$1"
    bytes=$(wc -c < "$1") || invalid "$1"
    [ "$bytes" -le 4096 ] || invalid "$1"
    value=
    # A single trailing LF is optional. Count bytes to reject extra lines
    # and embedded NULs even on shells that silently omit them during read.
    if IFS= read -r value < "$1"; then bytes=$((bytes-1)); fi
    [ "${#value}" -eq "$bytes" ] && [ "$bytes" -ge "$2" ] || invalid "$1"
    case "$value" in *[![:graph:]]*) invalid "$1" ;; esac
    printf '%s' "$value"
}

user=$(secret /run/secrets/tapedeck_root_user 3)
password=$(secret /run/secrets/tapedeck_root_password 8)
export MINIO_ROOT_USER="$user" MINIO_ROOT_PASSWORD="$password"
exec /usr/local/bin/minio server --address :9000 /data
