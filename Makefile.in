# Makefile for zlib
# Copyright (C) 1995-1998 Jean-loup Gailly.
# For conditions of distribution and use, see copyright notice in zlib.rs

# To compile and test, type:
#   ./configure; make test
# Normally configure builds both a static and a shared library.
# If you want to build just a static library, use: ./configure --static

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

STATICLIB=libz.a
SHAREDLIB=libz.so
SHAREDLIBV=libz.so.1.2.3.6
SHAREDLIBM=libz.so.1
LIBS=$(STATICLIB) $(SHAREDLIB) $(SHAREDLIBV)

TAR=tar
SHELL=/bin/sh
EXE=

prefix=/usr/local
exec_prefix = ${prefix}
libdir = ${exec_prefix}/lib
includedir = ${prefix}/include
mandir = ${prefix}/share/man
man3dir = ${mandir}/man3
pkgconfigdir = ${libdir}/pkgconfig

SRCS = lib.rs adler32.rs compress.rs crc32.rs deflate.rs gzclose.rs gzguts.rs gzio.rs gzlib.rs gzread.rs \
	gzwrite.rs infback.rs inffast.rs inffixed.rs inflate.rs inftrees.rs trees.rs uncompr.rs zconf.rs \
	zlib.rs zutil.rs

all: static shared

static: example$(EXE) minigzip$(EXE)

shared: $(SHAREDLIBV)

check: test

test: all teststatic

teststatic: static
	@echo hello world | ./minigzip | ./minigzip -d || \
	  echo '		*** minigzip test FAILED ***' ; \
	if ./example; then \
	  echo '		*** zlib test OK ***'; \
	else \
	  echo '		*** zlib test FAILED ***'; \
	fi

libz.a: $(SRCS) Cargo.toml
	$(CARGO) build $(CARGOFLAGS) --lib
	cp $(TARGET)/$@ $@

$(SHAREDLIBV): $(SRCS) Cargo.toml
	$(LDSHARED) $(CARGOFLAGS) --lib
	cp `ls $(TARGET)/libz.so $(TARGET)/libz.dylib 2>/dev/null` $@
	rm -f $(SHAREDLIB) $(SHAREDLIBM)
	ln -s $@ $(SHAREDLIB)
	ln -s $@ $(SHAREDLIBM)

example$(EXE): example.rs $(STATICLIB)
	$(CARGO) build $(CARGOFLAGS) --bin example
	cp $(TARGET)/$@ $@

minigzip$(EXE): minigzip.rs $(STATICLIB)
	$(CARGO) build $(CARGOFLAGS) --bin minigzip
	cp $(TARGET)/$@ $@

install-libs: $(LIBS)
	-@if [ ! -d $(DESTDIR)$(exec_prefix)  ]; then mkdir -p $(DESTDIR)$(exec_prefix); fi
	-@if [ ! -d $(DESTDIR)$(libdir)       ]; then mkdir -p $(DESTDIR)$(libdir); fi
	-@if [ ! -d $(DESTDIR)$(man3dir)      ]; then mkdir -p $(DESTDIR)$(man3dir); fi
	-@if [ ! -d $(DESTDIR)$(pkgconfigdir) ]; then mkdir -p $(DESTDIR)$(pkgconfigdir); fi
	cp $(LIBS) $(DESTDIR)$(libdir)
	cd $(DESTDIR)$(libdir); chmod 755 $(LIBS)
	cd $(DESTDIR)$(libdir); if test -f $(SHAREDLIBV); then \
	  rm -f $(SHAREDLIB) $(SHAREDLIBM); \
	  ln -s $(SHAREDLIBV) $(SHAREDLIB); \
	  ln -s $(SHAREDLIBV) $(SHAREDLIBM); \
	  (ldconfig || true)  >/dev/null 2>&1; \
	fi
	cp zlib.3 $(DESTDIR)$(man3dir)
	chmod 644 $(DESTDIR)$(man3dir)/zlib.3
	cp zlib.pc $(DESTDIR)$(pkgconfigdir)
	chmod 644 $(DESTDIR)$(pkgconfigdir)/zlib.pc
# ldconfig is for Linux

install: install-libs

uninstall:
	cd $(DESTDIR)$(libdir); rm -f libz.a; \
	if test -f $(SHAREDLIBV); then \
	  rm -f $(SHAREDLIBV) $(SHAREDLIB) $(SHAREDLIBM); \
	fi
	cd $(DESTDIR)$(man3dir); rm -f zlib.3
	cd $(DESTDIR)$(pkgconfigdir); rm -f zlib.pc

mostlyclean: clean
clean:
	$(CARGO) clean
	rm -f *~ example$(EXE) minigzip$(EXE) \
	   libz.* foo.gz so_locations \
	   maketree contrib/infback9/*.o

maintainer-clean: distclean
distclean:	clean
	cp -p Makefile.in Makefile
	rm -f zlib.pc .DS_Store

tags:
	etags *.rs
