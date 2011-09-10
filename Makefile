# Makefile for zlib
# Copyright (C) 1995 Jean-loup Gailly.
# For conditions of distribution and use, see copyright notice in zlib.rs

CARGO=cargo
CARGOFLAGS=--release
TARGET=target/release
#CARGOFLAGS=--features debug
#TARGET=target/debug

prefix=/usr/local

SRCS = lib.rs adler32.rs compress.rs crc32.rs gzio.rs uncompr.rs deflate.rs trees.rs \
       zutil.rs inflate.rs infblock.rs inftrees.rs infcodes.rs infutil.rs inffast.rs \
       zconf.rs zlib.rs

all: example minigzip inftest

test: all
	./example
	echo hello world | ./minigzip | ./minigzip -d

install: libgz.a
	-@mkdir $(prefix)/lib
	cp libgz.a $(prefix)/lib
	chmod 644 $(prefix)/lib/libgz.a

libgz.a: $(SRCS) Cargo.toml
	$(CARGO) build $(CARGOFLAGS) --lib
	cp $(TARGET)/$@ $@

example: example.rs libgz.a
	$(CARGO) build $(CARGOFLAGS) --bin $@
	cp $(TARGET)/$@ $@

minigzip: minigzip.rs libgz.a
	$(CARGO) build $(CARGOFLAGS) --bin $@
	cp $(TARGET)/$@ $@

inftest: inftest.rs libgz.a
	$(CARGO) build $(CARGOFLAGS) --bin $@
	cp $(TARGET)/$@ $@

clean:
	$(CARGO) clean
	rm -f example minigzip inftest libgz.a foo.gz

zip:
	zip -ul9 zlib README ChangeLog Makefile Makefile.??? Makefile.?? Cargo.toml *.rs

tgz:
	cd ..; tar cfz zlib/zlib.tgz zlib/README zlib/ChangeLog zlib/Makefile \
		zlib/Makefile.??? zlib/Makefile.?? zlib/Cargo.toml zlib/*.rs
