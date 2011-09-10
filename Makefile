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

LIBS=libz.a
SHAREDLIB=libz.so
SHAREDLIBV=libz.so.1.2.2.4
SHAREDLIBM=libz.so.1

TAR=tar
SHELL=/bin/sh
EXE=

prefix=/usr/local
exec_prefix = ${prefix}
libdir = ${exec_prefix}/lib
includedir = ${prefix}/include
mandir = ${prefix}/share/man
man3dir = ${mandir}/man3

SRCS = lib.rs adler32.rs compress.rs crc32.rs gzio.rs uncompr.rs deflate.rs trees.rs \
       zutil.rs inflate.rs infback.rs inftrees.rs inffast.rs \
       inffixed.rs zconf.rs zlib.rs

all: example$(EXE) minigzip$(EXE)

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

$(SHAREDLIBV): $(SRCS) Cargo.toml
	$(LDSHARED) $(CARGOFLAGS) --lib
	cp `ls $(TARGET)/libz.so $(TARGET)/libz.dylib 2>/dev/null` $@
	rm -f $(SHAREDLIB) $(SHAREDLIBM)
	ln -s $@ $(SHAREDLIB)
	ln -s $@ $(SHAREDLIBM)

example$(EXE): example.rs $(LIBS)
	$(CARGO) build $(CARGOFLAGS) --bin example
	cp $(TARGET)/$@ $@

minigzip$(EXE): minigzip.rs $(LIBS)
	$(CARGO) build $(CARGOFLAGS) --bin minigzip
	cp $(TARGET)/$@ $@

install: $(LIBS)
	-@if [ ! -d $(exec_prefix) ]; then mkdir -p $(exec_prefix); fi
	-@if [ ! -d $(libdir) ]; then mkdir -p $(libdir); fi
	-@if [ ! -d $(man3dir) ]; then mkdir -p $(man3dir); fi
	cp $(LIBS) $(libdir)
	cd $(libdir); chmod 755 $(LIBS)
	cd $(libdir); if test -f $(SHAREDLIBV); then \
	  rm -f $(SHAREDLIB) $(SHAREDLIBM); \
	  ln -s $(SHAREDLIBV) $(SHAREDLIB); \
	  ln -s $(SHAREDLIBV) $(SHAREDLIBM); \
	  (ldconfig || true)  >/dev/null 2>&1; \
	fi
	cp zlib.3 $(man3dir)
	chmod 644 $(man3dir)/zlib.3
# ldconfig is for Linux

uninstall:
	cd $(libdir); rm -f libz.a; \
	if test -f $(SHAREDLIBV); then \
	  rm -f $(SHAREDLIBV) $(SHAREDLIB) $(SHAREDLIBM); \
	fi
	cd $(man3dir); rm -f zlib.3

mostlyclean: clean
clean:
	$(CARGO) clean
	rm -f *~ example$(EXE) minigzip$(EXE) \
	   libz.* foo.gz so_locations \
	   maketree contrib/infback9/*.o

maintainer-clean: distclean
distclean:	clean
	cp -p Makefile.in Makefile
	rm -f .DS_Store

tags:
	etags *.rs
