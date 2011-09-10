//! Rust translation of zlib. This is an altered version of zlib, not the original software.
//! See the copyright notice in zlib.rs.

#[macro_use]
pub mod zutil;
#[macro_use]
mod infutil;

mod adler32;
mod compress;
mod crc32;
mod deflate;
mod gzio;
mod infblock;
mod infcodes;
mod inffast;
mod inffixed;
mod inflate;
pub mod inftrees;
mod trees;
mod uncompr;
pub mod zconf;
pub mod zlib;
