# Makefile for zlib
# Copyright (C) 1995-1996 Jean-loup Gailly.
# For conditions of distribution and use, see copyright notice in zlib.rs

CARGO=cargo
CARGOFLAGS=--release
TARGET=target/release
#CARGOFLAGS=--features debug
#TARGET=target/debug

prefix=/usr/local
exec_prefix = ${prefix}

SRCS = lib.rs adler32.rs compress.rs crc32.rs gzio.rs uncompr.rs deflate.rs trees.rs \
       zutil.rs inflate.rs infblock.rs inftrees.rs infcodes.rs infutil.rs inffast.rs \
       zconf.rs zlib.rs

all: example minigzip

test: all
	./example
	echo hello world | ./minigzip | ./minigzip -d

install: libz.a
	-@mkdir $(exec_prefix)/lib
	cp libz.a $(exec_prefix)/lib
	chmod 644 $(exec_prefix)/lib/libz.a

libz.a: $(SRCS) Cargo.toml
	$(CARGO) build $(CARGOFLAGS) --lib
	cp $(TARGET)/$@ $@

example: example.rs libz.a
	$(CARGO) build $(CARGOFLAGS) --bin $@
	cp $(TARGET)/$@ $@

minigzip: minigzip.rs libz.a
	$(CARGO) build $(CARGOFLAGS) --bin $@
	cp $(TARGET)/$@ $@

clean:
	$(CARGO) clean
	rm -f example minigzip libz.a foo.gz

zip:
	zip -ul9 zlib README ChangeLog Makefile Make????.??? Makefile.?? \
	  descrip.mms Cargo.toml *.rs

tgz:
	cd ..; tar cfz zlib/zlib.tgz zlib/README zlib/ChangeLog zlib/Makefile \
	  zlib/Make????.??? zlib/Makefile.?? zlib/descrip.mms zlib/Cargo.toml zlib/*.rs

TAGS:
	etags *.rs
