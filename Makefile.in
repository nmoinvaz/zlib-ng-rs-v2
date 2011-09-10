# Makefile for zlib
# Copyright (C) 1995-1998 Jean-loup Gailly.
# For conditions of distribution and use, see copyright notice in zlib.rs

# To compile and test, type:
#   ./configure; make test
# The call of configure is optional if you don't have special requirements
# If you wish to build zlib as a shared library, use: ./configure -s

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

VER=1.2.0.6
LIBS=libz.a
SHAREDLIB=libz.so

TAR=tar
SHELL=/bin/sh

prefix=/usr/local
exec_prefix = ${prefix}
libdir = ${exec_prefix}/lib
includedir = ${prefix}/include
mandir = ${prefix}/share/man
man3dir = ${mandir}/man3

SRCS = lib.rs adler32.rs compress.rs crc32.rs gzio.rs uncompr.rs deflate.rs trees.rs \
       zutil.rs inflate.rs infback.rs inftrees.rs inffast.rs \
       inffixed.rs zconf.rs zlib.rs

# Note: this has not been updated for zlib 1.2.0
DISTFILES = README FAQ INDEX ChangeLog configure Make*[a-z0-9] Cargo.toml *.rs *.mms \
  algorithm.txt zlib.3 zlib.html \
  msdos/Make*[a-z0-9] msdos/zlib.def msdos/zlib.rc \
  nt/Make*[a-z0-9] nt/zlib.dnt amiga/Make*.??? os2/M*.os2 os2/zlib.def \
  contrib/RE*.contrib contrib/*.txt contrib/asm386/*.asm contrib/asm386/*.c \
  contrib/asm386/*.bat contrib/asm386/zlibvc.d?? contrib/asm[56]86/*.?86 \
  contrib/asm[56]86/*.S contrib/iostream/*.cpp \
  contrib/iostream/*.h  contrib/iostream2/*.h contrib/iostream2/*.cpp \
  contrib/untgz/Makefile contrib/untgz/*.c contrib/untgz/*.w32 \
  contrib/minizip/[CM]*[pe] contrib/minizip/*.[ch] contrib/minizip/*.[td]?? \
  contrib/delphi*/*.???

all: example minigzip

check: test
test: all
	@LD_LIBRARY_PATH=.:$(LD_LIBRARY_PATH) ; export LD_LIBRARY_PATH; \
	echo hello world | ./minigzip | ./minigzip -d || \
	  echo '		*** minigzip test FAILED ***' ; \
	if ./example; then \
	  echo '		*** zlib test OK ***'; \
	else \
	  echo '		*** zlib test FAILED ***'; \
	fi

libz.a: $(SRCS) Cargo.toml
	$(CARGO) build $(CARGOFLAGS) --lib
	cp $(TARGET)/$@ $@

$(SHAREDLIB).$(VER): $(SRCS) Cargo.toml
	$(LDSHARED) $(CARGOFLAGS) --lib
	cp `ls $(TARGET)/libz.so $(TARGET)/libz.dylib 2>/dev/null` $@
	rm -f $(SHAREDLIB) $(SHAREDLIB).1
	ln -s $@ $(SHAREDLIB)
	ln -s $@ $(SHAREDLIB).1

example: example.rs $(LIBS)
	$(CARGO) build $(CARGOFLAGS) --bin $@
	cp $(TARGET)/$@ $@

minigzip: minigzip.rs $(LIBS)
	$(CARGO) build $(CARGOFLAGS) --bin $@
	cp $(TARGET)/$@ $@

install: $(LIBS)
	-@if [ ! -d $(exec_prefix) ]; then mkdir $(exec_prefix); fi
	-@if [ ! -d $(libdir) ]; then mkdir $(libdir); fi
	-@if [ ! -d $(man3dir) ]; then mkdir $(man3dir); fi
	cp $(LIBS) $(libdir)
	cd $(libdir); chmod 755 $(LIBS)
	cd $(libdir); if test -f $(SHAREDLIB).$(VER); then \
	  rm -f $(SHAREDLIB) $(SHAREDLIB).1; \
	  ln -s $(SHAREDLIB).$(VER) $(SHAREDLIB); \
	  ln -s $(SHAREDLIB).$(VER) $(SHAREDLIB).1; \
	  (ldconfig || true)  >/dev/null 2>&1; \
	fi
	cp zlib.3 $(man3dir)
	chmod 644 $(man3dir)/zlib.3
# ldconfig is for Linux

uninstall:
	cd $(libdir); rm -f libz.a; \
	if test -f $(SHAREDLIB).$(VER); then \
	  rm -f $(SHAREDLIB).$(VER) $(SHAREDLIB) $(SHAREDLIB).1; \
	fi
	cd $(man3dir); rm -f zlib.3

mostlyclean: clean
clean:
	$(CARGO) clean
	rm -f *~ example minigzip libz.a libz.so* foo.gz so_locations \
	   maketree contrib/infback9/*.o

maintainer-clean: distclean
distclean:	clean
	cp -p Makefile.in Makefile
	rm -f .DS_Store

zip:
	echo Warning: this has not been updated for zlib 1.2.0 -- do not use
	mv Makefile Makefile~; cp -p Makefile.in Makefile
	rm -f test.rs ztest*.rs contrib/minizip/test.zip
	v=`sed -n -e 's/\.//g' -e '/ZLIB_VERSION:/s/.*"\(.*\)".*/\1/p' < zlib.rs`;\
	zip -ul9 zlib$$v $(DISTFILES)
	mv Makefile~ Makefile

dist:
	echo Warning: this has not been updated for zlib 1.2.0 -- do not use
	mv Makefile Makefile~; cp -p Makefile.in Makefile
	rm -f test.rs ztest*.rs contrib/minizip/test.zip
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
