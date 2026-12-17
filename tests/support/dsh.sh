#!/bin/sh
# Each test links this script into the directory containing its own profiles.
dir=${0%/*}
printf '%s\n' "$*" >> "$dir/dump-args.txt"
case "$*" in
    *no-tools.patch.yml*) profile=composed.yml ;;
    *--dump-default-config*) profile=shipped.yml ;;
    *) profile=dump.yml ;;
esac
PATH=/usr/bin:/bin
cat "$dir/$profile"
