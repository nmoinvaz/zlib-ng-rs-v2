#!/bin/sh
# Verify that the various build systems install the same package on a Unixlike system
set -ex

# If suffix not set to "", default to -ng
suffix=${suffix--ng}

# Use same compiler for make and cmake builds
if test "$CC"x = ""x
then
  if clang --version
  then
    export CC=clang
  elif gcc --version
  then
    export CC=gcc
  fi
fi

# New build system
# Happens to delete top-level zconf.h
# (which itself is a bug, https://github.com/madler/zlib/issues/162 )
# which triggers another bug later in configure,
# https://github.com/madler/zlib/issues/499
rm -rf btmp2 pkgtmp2
mkdir btmp2 pkgtmp2
export DESTDIR=$(pwd)/pkgtmp2
cd btmp2
  cmake -G Ninja ..
  ninja -v
  ninja install
cd ..

# Original build system
rm -rf btmp1 pkgtmp1
mkdir btmp1 pkgtmp1
export DESTDIR=$(pwd)/pkgtmp1
cd btmp1
  case $(uname) in
  Darwin)
    export LDFLAGS="-Wl,-headerpad_max_install_names"
    ;;
  Linux)
    if grep -i fedora /etc/os-release > /dev/null
    then
        # Note: Fedora patches cmake to use -O2 in release, which
        # does not match the -O3 configure sets :-(
        export CFLAGS="-O2 -DNDEBUG"
    fi
    ;;
  esac
  ../configure
  make
  make install
cd ..

# cargo and CMake give the compiler different crate hashes, so their libraries never have the same bits.
# Compare the names of all files, the pkg-config file and the symbols instead.
list_package() {
  (cd $1; find . ! -type d ! -name '*.cmake' | sort)
  cat $(find $1 -type f -name '*.pc')
  for lib in $(cd $1; find . -type f -name '*.a' -o -type f -name '*.so.*' -o -type f -name '*.dylib' | sort); do
    dynamic=
    case $lib in
    *.so.*) dynamic=-D;;
    esac
    echo "== $lib"
    # The names that Rust makes up have the hash in them
    ${NM:-${CHOST:+$CHOST-}nm} -g $dynamic --defined-only $1/$lib | sed -n 's/^[0-9a-f]* \([A-Za-z] .*\)/\1/p' | grep -vE ' _+(R|ZN)| _?anon\.' | sort -u
  done
}

list_package pkgtmp1 > pkgtmp1.txt
list_package pkgtmp2 > pkgtmp2.txt
if diff -u pkgtmp1.txt pkgtmp2.txt
then
  echo "pkgcheck-cmake-same-package PASS ($(grep -c '^[A-Za-z] ' pkgtmp1.txt) symbols)"
else
  echo pkgcheck-cmake-same-package FAIL
  exit 1
fi
