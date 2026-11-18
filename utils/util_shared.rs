/* util_shared.rs -- Portability macros shared by the command-line utilities
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

/* Default read/write i/o buffer size based on GZBUFSIZE */
/* CVE2018-* checks fail if buffer is not at least 48K */
pub const GZBUFSIZE: i32 = 131072;
