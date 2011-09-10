# Makefile for zlib
# Copyright (C) 1995-1996 Jean-loup Gailly.
# For conditions of distribution and use, see copyright notice in zlib.rs

# To compile and test, type:
#   ./configure; make test
# The call of configure is optional if you don't have special requirements

# To install /usr/local/lib/libz.*, type:
#    make install
# To install in $HOME instead of /usr/local, use:
#    make install prefix=$HOME

CARGO=cargo

CARGOFLAGS=--release
TARGET=target/release
#CARGOFLAGS=--features debug
#TARGET=target/debug

LDSHARED=$(CARGO) rustc --crate-type cdylib

VER=1.0
LIBS=libz.a

TAR=tar

prefix=/usr/local
exec_prefix = $(prefix)

SRCS = lib.rs adler32.rs compress.rs crc32.rs gzio.rs uncompr.rs deflate.rs trees.rs \
       zutil.rs inflate.rs infblock.rs inftrees.rs infcodes.rs infutil.rs inffast.rs \
       zconf.rs zlib.rs

DISTFILES = README ChangeLog configure Makefile.in Makefile Makefile.msc \
	    Makefile.bor Makefile.tc Make_vms.com descrip.mms Cargo.toml *.rs

all: example minigzip

test: all
	./example
	echo hello world | ./minigzip | ./minigzip -d

libz.a: $(SRCS) Cargo.toml
	$(CARGO) build $(CARGOFLAGS) --lib
	cp $(TARGET)/$@ $@

libz.so.$(VER): $(SRCS) Cargo.toml
	$(LDSHARED) $(CARGOFLAGS) --lib
	cp `ls $(TARGET)/libz.so $(TARGET)/libz.dylib 2>/dev/null` $@
	rm -f libz.so; ln -s $@ libz.so

example: example.rs $(LIBS)
	$(CARGO) build $(CARGOFLAGS) --bin $@
	cp $(TARGET)/$@ $@

minigzip: minigzip.rs $(LIBS)
	$(CARGO) build $(CARGOFLAGS) --bin $@
	cp $(TARGET)/$@ $@

install: $(LIBS)
	-@if [ ! $(exec_prefix)/lib ]; then mkdir $(exec_prefix)/lib; fi
	cp $(LIBS) $(exec_prefix)/lib
	cd $(exec_prefix)/lib; chmod 644 $(LIBS)
	cd $(exec_prefix)/lib; if test -f libz.so.$(VER); then \
	  ln -s libz.so.$(VER) libz.so; \
	fi

uninstall:
	cd $(exec_prefix)/lib; rm -f $(LIBS); \
	if test -f libz.so; then \
	 rm -f libz.so.$(VER) libz.so; \
	fi

clean:
	$(CARGO) clean
	rm -f *~ example minigzip libz.a libz.so* foo.gz

zip:
	mv Makefile Makefile~; cp -p Makefile.in Makefile
	v=`sed -n -e 's/\./-/' -e '/ZLIB_VERSION:/s/.*"\(.*\)".*/\1/p' < zlib.rs`;\
	zip -ul9 zlib-$$v $(DISTFILES)
	mv Makefile~ Makefile

dist:
	mv Makefile Makefile~; cp -p Makefile.in Makefile
	d=zlib-`sed -n '/ZLIB_VERSION:/s/.*"\(.*\)".*/\1/p' < zlib.rs`;\
	rm -f $$d.tar.gz; \
	if test ! -d ../$$d; then rm -f ../$$d; ln -s `pwd` ../$$d; fi; \
	files=""; \
	for f in $(DISTFILES); do files="$$files $$d/$$f"; done; \
	cd ..; \
	GZIP=-9 $(TAR) chofz $$d/$$d.tar.gz $$files; \
	if test ! -d $$d; then rm -f $$d; fi
	mv Makefile~ Makefile

tags:
	etags *.rs
