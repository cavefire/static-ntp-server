#!/bin/sh
# Turns the add-on options (/data/options.json) into sns command-line arguments.
set -e
OPTS=/data/options.json

set -- \
	--time "$(jq -r .time "$OPTS")" \
	--upstream-server "$(jq -r .upstream_server "$OPTS")" \
	--port "$(jq -r .port "$OPTS")"

for client in $(jq -r '.clients[]' "$OPTS"); do
	set -- "$@" -c "$client"
done

exec /usr/bin/sns "$@"
