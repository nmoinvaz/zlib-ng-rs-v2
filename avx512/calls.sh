#!/usr/bin/env bash
# calls.sh <program> <argument>...: how often each version of inflate_fast and chunkmemset_safe is called
b=(); while read -r s; do b+=(-ex "break *'$s'"); done < <(nm "$1" | awk '/ [tT] .*(inflate_fast|chunkmemset_safe)_/ {print $3}')
printf 'python\nimport gdb\nfor b in gdb.breakpoints(): b.ignore_count = 1000000000\nend\n' > calls.$$.gdb
timeout 150 gdb -nx -batch -iex 'set debuginfod enabled off' "${b[@]}" -x calls.$$.gdb -ex "run ${*:2}" -ex 'python
for b in gdb.breakpoints(): print("CALLS", b.hit_count, b.location)' -ex quit "$1" > calls.$$.out 2>&1
grep '^CALLS' calls.$$.out | sed -E 's/\*.*[0-9](inflate_fast|chunkmemset)/\1/; s/.$//' | awk '$2 > 0' || true
grep -q '^CALLS' calls.$$.out || tail -5 calls.$$.out
