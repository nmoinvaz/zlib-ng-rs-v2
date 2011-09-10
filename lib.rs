//! Rust translation of zlib. This is an altered version of zlib, not the original software.
//! See the copyright notice in zlib.rs.

#[macro_use]
pub mod zutil;

mod adler32;
mod compress;
mod crc32;
mod deflate;
mod gzclose;
mod gzguts;
mod gzio;
mod gzlib;
mod gzread;
mod gzwrite;
mod infback;
mod inffast;
mod inffixed;
mod inflate;
mod inftrees;
mod trees;
mod uncompr;
pub mod zconf;
pub mod zlib;
