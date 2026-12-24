#!/bin/sh
# SPDX-License-Identifier: MIT
# Exercise the entrypoint against temporary files and a stub, never a real store.
set -eu
cd "$(dirname "$0")/.."
umask 077
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
grep -Fq '!scripts/start-minio.sh' .dockerignore
grep -Fq 'ENTRYPOINT ["/bin/sh", "/usr/local/bin/start-minio.sh"]' Dockerfile.minio
[ "$(grep -Fc 'TAPEDECK_MINIO_SECRETS_DIR:?' compose.minio.yaml)" -eq 2 ]
if grep -Eq 'MINIO_ROOT_|TAPEDECK_MINIO_(PASSWORD|USER)' compose.minio.yaml; then
    echo "Unexpected credential interpolation in Compose" >&2
    exit 1
fi
sed -e 's|/run/secrets/|./|g' -e 's|/usr/local/bin/minio |./stub |' scripts/start-minio.sh > "$tmp/start"
grep -Fxq "exec ./stub server --address :9000 /data" "$tmp/start"
cd "$tmp"
cat > stub <<'SCRIPT'
#!/bin/sh
set -eu
[ "$#" = 4 ] && [ "$*" = "server --address :9000 /data" ] || exit 1
[ "$MINIO_ROOT_USER" = "$(cat tapedeck_root_user)" ]
[ "$MINIO_ROOT_PASSWORD" = "$(cat tapedeck_root_password)" ]
printf 'started\n'
SCRIPT
chmod 700 stub
u=tapedeck_root_user
p=tapedeck_root_password
run() { env -i PATH="$PATH" "${TEST_SHELL:-/bin/sh}" ./start; }
reject() {
    if run >out 2>err || [ -s out ] || ! grep -q '^Supply a readable' err; then
        echo "Entry point did not refuse invalid input" >&2
        exit 1
    fi
}
reject
openssl rand -hex 10 > "$u"
reject
: > "$p"
reject
printf '   \n' > "$p"
reject
openssl rand -hex 2 > "$p"
reject
openssl rand -hex 12 > "$p"
printf '\n' >> "$p"
reject
openssl rand -hex 12 > "$p"
printf '\000' >> "$p"
reject
openssl rand -hex 24 > "$p"
: > "$u"
reject
openssl rand -hex 10 > "$u"
[ "$(run 2>err)" = started ] && [ ! -s err ] || exit 1
printf '%s' "$(openssl rand -hex 24)" > "$p"
[ "$(run 2>err)" = started ] && [ ! -s err ] || exit 1
echo "PASS missing, empty, blank, short, multiline and binary secrets refused. Generated inputs reach the stub."
