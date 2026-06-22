/* mips_natives.rs -- MIPS compile-time feature detection macros.
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

pub const MIPS_MSA_NATIVE: bool = cfg!(all(feature = "mips_msa", target_feature = "msa"));
