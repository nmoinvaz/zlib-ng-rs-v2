/* zlib_name_mangling.rs -- the names of all exported symbols, with a prefix if one was set
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* configure sets the environment variable that this feature reads. */
#[cfg(feature = "zlib_symbol_prefix")]
macro_rules! ZLIB_SYMBOL_PREFIX {
    () => { env!("ZLIB_SYMBOL_PREFIX") };
}
#[cfg(not(feature = "zlib_symbol_prefix"))]
macro_rules! ZLIB_SYMBOL_PREFIX {
    () => { "" };
}

macro_rules! SYMBOL {
    ($name:literal) => { concat!(ZLIB_SYMBOL_PREFIX!(), $name) };
}
