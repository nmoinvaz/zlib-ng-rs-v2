#!/bin/sh
# exportcheck.sh -- Fails if a static library exposes symbols beyond the public API

# Copyright (C) 2026 Nathan Moinvaziri
# Licensed under the Zlib license, see LICENSE.md for details

# Every function or object with default visibility in the archive must be reexported
# by zlib.rs or listed in the global section of the linker map. Anything else is
# exported by mistake and would leak into the dynamic symbol table of any shared library that
# links the archive.

set -e
TESTDIR="$(cd "$(dirname "$0")"; pwd)"
SRCDIR="$(dirname "$TESTDIR")"

usage() {
    cat <<_EOF_
Usage: $0 [--zlib-compat] [--symbol-prefix=PREFIX] [--allow=SYMBOL] ARCHIVE
Check that every visible symbol in ARCHIVE is declared in zlib.rs or the linker map.
Options:
--zlib-compat          - check the zlib-compatible flavor of zlib-ng.
--symbol-prefix=PREFIX - prefix given to exported symbols via ZLIB_SYMBOL_PREFIX.
--allow=SYMBOL         - permit SYMBOL even though it is not declared.
Obeys NM and READELF.
_EOF_
}

compat=false
prefix=""
allowed=""
archive=""
for arg in "$@"; do
    case "$arg" in
    --zlib-compat) compat=true ;;
    --symbol-prefix=*) prefix="${arg#*=}" ;;
    --allow=*) allowed="$allowed
${arg#*=}" ;;
    -h|--help) usage; exit 0 ;;
    -*) echo "Unknown option: $arg"; usage; exit 1 ;;
    *) archive="$arg" ;;
    esac
done
if test -z "$archive"; then
    usage
    exit 1
fi

if $compat; then
    ng=""
    mapfile="$SRCDIR/zlib.map.in"
else
    ng="zng_"
    mapfile="$SRCDIR/zlib-ng.map.in"
fi

# Defined symbols that are visible outside the archive, without mangled names and those of the standard library
own='/^[^ ].*[(].*[)]:?$|^[^ ]*[.]o:$/ { own = /[.]z[.][0-9a-f]+-cgu/ } own && !/ _+R[A-Z]/'
case "$(uname -s)" in
Darwin)
    visible=$(${NM:-nm} -m "$archive" | awk "$own" \
        | sed -n 's/^[0-9a-f]* ([^)]*) \(\[[^]]*\] \)*\(weak \)\{0,1\}external _\([^ ]*\).*/\3/p' | sort -u)
    ;;
*)
    visible=$(${READELF:-readelf} -sW "$archive" | awk "$own" \
        | awk '$4 ~ /^(FUNC|OBJECT|IFUNC)$/ && $5 ~ /^(GLOBAL|WEAK)$/ && $6 == "DEFAULT" && $7 ~ /^[0-9]+$/ { print $8 }' | sort -u)
    ;;
esac
# The archive always defines the public API, so an empty list means the tool output was not parsed
if test -z "$visible"; then
    echo "exportcheck: FAIL: no visible symbols found in $archive"
    exit 1
fi

# Functions that zlib.rs has or reexports
declared=$(sed -n 's/^ *pub use \(crate::\)\{0,1\}[a-z0-9_]*::{*\([A-Za-z0-9_, ]*\)}*;.*/\2/p; s/^ *pub unsafe fn \([A-Za-z0-9_]*\)(.*/\1/p' "$SRCDIR/zlib.rs" \
    | tr ',' '\n' | sed "s/.* as //; s/ //g; s/^zng_//; s/^/$prefix$ng/")
# Symbols declared in the global sections of the linker map
declared="$declared
$(sed "s/@ZLIB_SYMBOL_PREFIX@/$prefix/g" "$mapfile" \
    | awk '/[{]/ { global = 1; next }
           /global:/ { global = 1; next }
           /local:/ { global = 0; next }
           /[}]/ { next }
           global && /;/ && !/\*/ { sub(/^[ \t]+/, ""); sub(/;.*/, ""); print }')
$allowed"

# Declared symbols come first, then a separator, then the visible symbols to check
unexpected=$(printf '%s\n--\n%s\n' "$declared" "$visible" \
    | awk '/^--$/ { checking = 1; next }
           !checking { known[$0] = 1; next }
           !known[$0]')
if test -n "$unexpected"; then
    echo "exportcheck: FAIL: symbols visible in $archive but not declared for export:"
    printf '%s\n' "$unexpected" | sed 's/^/  /'
    exit 1
fi
echo "exportcheck: OK: $(printf '%s\n' "$visible" | grep -c .) visible symbols, all declared for export"
