//! Rust translation of zlib. This is an altered version of zlib, not the original software.
//! See the copyright notice in zlib.rs.

#[macro_use]
pub mod zutil;

mod adler32;
#[cfg(not(feature = "z_solo"))]
mod compress;
mod crc32;
#[cfg(feature = "have_pclmulqdq")]
mod crc_folding;
mod deflate;
#[cfg(feature = "use_quick")]
mod deflate_quick;
#[cfg(feature = "have_sse2")]
mod fill_window_sse;
#[cfg(not(feature = "z_solo"))]
mod gzclose;
#[cfg(not(feature = "z_solo"))]
mod gzguts;
#[cfg(not(feature = "z_solo"))]
mod gzlib;
#[cfg(not(feature = "z_solo"))]
mod gzread;
#[cfg(not(feature = "z_solo"))]
mod gzwrite;
mod infback;
mod inffast;
mod inffixed;
#[doc(hidden)]
pub mod inflate;
#[doc(hidden)]
pub mod inftrees;
mod trees;
#[cfg(not(feature = "z_solo"))]
mod uncompr;
#[cfg(any(feature = "x86", feature = "x86_64"))]
mod x86;
pub mod zconf;
pub mod zlib;
