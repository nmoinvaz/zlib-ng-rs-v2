/*
 * gzlog.rs
 * Copyright (C) 2004, 2008, 2012 Mark Adler, all rights reserved
 * For conditions of distribution and use, see copyright notice in gzlog.rs
 * version 2.2, 14 Aug 2012
 */

/*
   gzlog provides a mechanism for frequently appending short strings to a gzip
   file that is efficient both in execution time and compression ratio.  The
   strategy is to write the short strings in an uncompressed form to the end of
   the gzip file, only compressing when the amount of uncompressed data has
   reached a given threshold.

   gzlog also provides protection against interruptions in the process due to
   system crashes.  The status of the operation is recorded in an extra field
   in the gzip file, and is only updated once the gzip file is brought to a
   valid state.  The last data to be appended or compressed is saved in an
   auxiliary file, so that if the operation is interrupted, it can be completed
   the next time an append operation is attempted.

   gzlog maintains another auxiliary file with the last 32K of data from the
   compressed portion, which is preloaded for the compression of the subsequent
   data.  This minimizes the impact to the compression ratio of appending.
 */

/*
   Operations Concept:

   Files (log name "foo"):
   foo.gz -- gzip file with the complete log
   foo.add -- last message to append or last data to compress
   foo.dict -- dictionary of the last 32K of data for next compression
   foo.temp -- temporary dictionary file for compression after this one
   foo.lock -- lock file for reading and writing the other files
   foo.repairs -- log file for log file recovery operations (not compressed)

   gzip file structure:
   - fixed-length (no file name) header with extra field (see below)
   - compressed data ending initially with empty stored block
   - uncompressed data filling out originally empty stored block and
     subsequent stored blocks as needed (16K max each)
   - gzip trailer
   - no junk at end (no other gzip streams)

   When appending data, the information in the first three items above plus the
   foo.add file are sufficient to recover an interrupted append operation.  The
   extra field has the necessary information to restore the start of the last
   stored block and determine where to append the data in the foo.add file, as
   well as the crc and length of the gzip data before the append operation.

   The foo.add file is created before the gzip file is marked for append, and
   deleted after the gzip file is marked as complete.  So if the append
   operation is interrupted, the data to add will still be there.  If due to
   some external force, the foo.add file gets deleted between when the append
   operation was interrupted and when recovery is attempted, the gzip file will
   still be restored, but without the appended data.

   When compressing data, the information in the first two items above plus the
   foo.add file are sufficient to recover an interrupted compress operation.
   The extra field has the necessary information to find the end of the
   compressed data, and contains both the crc and length of just the compressed
   data and of the complete set of data including the contents of the foo.add
   file.

   Again, the foo.add file is maintained during the compress operation in case
   of an interruption.  If in the unlikely event the foo.add file with the data
   to be compressed is missing due to some external force, a gzip file with
   just the previous compressed data will be reconstructed.  In this case, all
   of the data that was to be compressed is lost (approximately one megabyte).
   This will not occur if all that happened was an interruption of the compress
   operation.

   The third state that is marked is the replacement of the old dictionary with
   the new dictionary after a compress operation.  Once compression is
   complete, the gzip file is marked as being in the replace state.  This
   completes the gzip file, so an interrupt after being so marked does not
   result in recompression.  Then the dictionary file is replaced, and the gzip
   file is marked as completed.  This state prevents the possibility of
   restarting compression with the wrong dictionary file.

   All three operations are wrapped by a lock/unlock procedure.  In order to
   gain exclusive access to the log files, first a foo.lock file must be
   exclusively created.  When all operations are complete, the lock is
   released by deleting the foo.lock file.  If when attempting to create the
   lock file, it already exists and the modify time of the lock file is more
   than five minutes old (set by the PATIENCE define below), then the old
   lock file is considered stale and deleted, and the exclusive creation of
   the lock file is retried.  To assure that there are no false assessments
   of the staleness of the lock file, the operations periodically touch the
   lock file to update the modified date.

   Following is the definition of the extra field with all of the information
   required to enable the above append and compress operations and their
   recovery if interrupted.  Multi-byte values are stored little endian
   (consistent with the gzip format).  File pointers are eight bytes long.
   The crc's and lengths for the gzip trailer are four bytes long.  (Note that
   the length at the end of a gzip file is used for error checking only, and
   for large files is actually the length modulo 2^32.)  The stored block
   length is two bytes long.  The gzip extra field two-byte identification is
   "ap" for append.  It is assumed that writing the extra field to the file is
   an "atomic" operation.  That is, either all of the extra field is written
   to the file, or none of it is, if the operation is interrupted right at the
   point of updating the extra field.  This is a reasonable assumption, since
   the extra field is within the first 52 bytes of the file, which is smaller
   than any expected block size for a mass storage device (usually 512 bytes or
   larger).

   Extra field (35 bytes):
   - Pointer to first stored block length -- this points to the two-byte length
     of the first stored block, which is followed by the two-byte, one's
     complement of that length.  The stored block length is preceded by the
     three-bit header of the stored block, which is the actual start of the
     stored block in the deflate format.  See the bit offset field below.
   - Pointer to the last stored block length.  This is the same as above, but
     for the last stored block of the uncompressed data in the gzip file.
     Initially this is the same as the first stored block length pointer.
     When the stored block gets to 16K (see the MAX_STORE define), then a new
     stored block as added, at which point the last stored block length pointer
     is different from the first stored block length pointer.  When they are
     different, the first bit of the last stored block header is eight bits, or
     one byte back from the block length.
   - Compressed data crc and length.  This is the crc and length of the data
     that is in the compressed portion of the deflate stream.  These are used
     only in the event that the foo.add file containing the data to compress is
     lost after a compress operation is interrupted.
   - Total data crc and length.  This is the crc and length of all of the data
     stored in the gzip file, compressed and uncompressed.  It is used to
     reconstruct the gzip trailer when compressing, as well as when recovering
     interrupted operations.
   - Final stored block length.  This is used to quickly find where to append,
     and allows the restoration of the original final stored block state when
     an append operation is interrupted.
   - First stored block start as the number of bits back from the final stored
     block first length byte.  This value is in the range of 3..10, and is
     stored as the low three bits of the final byte of the extra field after
     subtracting three (0..7).  This allows the last-block bit of the stored
     block header to be updated when a new stored block is added, for the case
     when the first stored block and the last stored block are the same.  (When
     they are different, the numbers of bits back is known to be eight.)  This
     also allows for new compressed data to be appended to the old compressed
     data in the compress operation, overwriting the previous first stored
     block, or for the compressed data to be terminated and a valid gzip file
     reconstructed on the off chance that a compression operation was
     interrupted and the data to compress in the foo.add file was deleted.
   - The operation in process.  This is the next two bits in the last byte (the
     bits under the mask 0x18).  The are interpreted as 0: nothing in process,
     1: append in process, 2: compress in process, 3: replace in process.
   - The top three bits of the last byte in the extra field are reserved and
     are currently set to zero.

   Main procedure:
   - Exclusively create the foo.lock file using the O_CREAT and O_EXCL modes of
     the system open() call.  If the modify time of an existing lock file is
     more than PATIENCE seconds old, then the lock file is deleted and the
     exclusive create is retried.
   - Load the extra field from the foo.gz file, and see if an operation was in
     progress but not completed.  If so, apply the recovery procedure below.
   - Perform the append procedure with the provided data.
   - If the uncompressed data in the foo.gz file is 1MB or more, apply the
     compress procedure.
   - Delete the foo.lock file.

   Append procedure:
   - Put what to append in the foo.add file so that the operation can be
     restarted if this procedure is interrupted.
   - Mark the foo.gz extra field with the append operation in progress.
   + Restore the original last-block bit and stored block length of the last
     stored block from the information in the extra field, in case a previous
     append operation was interrupted.
   - Append the provided data to the last stored block, creating new stored
     blocks as needed and updating the stored blocks last-block bits and
     lengths.
   - Update the crc and length with the new data, and write the gzip trailer.
   - Write over the extra field (with a single write operation) with the new
     pointers, lengths, and crc's, and mark the gzip file as not in process.
     Though there is still a foo.add file, it will be ignored since nothing
     is in process.  If a foo.add file is leftover from a previously
     completed operation, it is truncated when writing new data to it.
   - Delete the foo.add file.

   Compress and replace procedures:
   - Read all of the uncompressed data in the stored blocks in foo.gz and write
     it to foo.add.  Also write foo.temp with the last 32K of that data to
     provide a dictionary for the next invocation of this procedure.
   - Rewrite the extra field marking foo.gz with a compression in process.
   * If there is no data provided to compress (due to a missing foo.add file
     when recovering), reconstruct and truncate the foo.gz file to contain
     only the previous compressed data and proceed to the step after the next
     one.  Otherwise ...
   - Compress the data with the dictionary in foo.dict, and write to the
     foo.gz file starting at the bit immediately following the last previously
     compressed block.  If there is no foo.dict, proceed anyway with the
     compression at slightly reduced efficiency.  (For the foo.dict file to be
     missing requires some external failure beyond simply the interruption of
     a compress operation.)  During this process, the foo.lock file is
     periodically touched to assure that that file is not considered stale by
     another process before we're done.  The deflation is terminated with a
     non-last empty static block (10 bits long), that is then located and
     written over by a last-bit-set empty stored block.
   - Append the crc and length of the data in the gzip file (previously
     calculated during the append operations).
   - Write over the extra field with the updated stored block offsets, bits
     back, crc's, and lengths, and mark foo.gz as in process for a replacement
     of the dictionary.
   @ Delete the foo.add file.
   - Replace foo.dict with foo.temp.
   - Write over the extra field, marking foo.gz as complete.

   Recovery procedure:
   - If not a replace recovery, read in the foo.add file, and provide that data
     to the appropriate recovery below.  If there is no foo.add file, provide
     a zero data length to the recovery.  In that case, the append recovery
     restores the foo.gz to the previous compressed + uncompressed data state.
     For the the compress recovery, a missing foo.add file results in foo.gz
     being restored to the previous compressed-only data state.
   - Append recovery:
     - Pick up append at + step above
   - Compress recovery:
     - Pick up compress at * step above
   - Replace recovery:
     - Pick up compress at @ step above
   - Log the repair with a date stamp in foo.repairs
 */

/* gzlog.rs
  Copyright (C) 2004, 2008, 2012 Mark Adler, all rights reserved
  version 2.2, 14 Aug 2012

  This software is provided 'as-is', without any express or implied
  warranty.  In no event will the author be held liable for any damages
  arising from the use of this software.

  Permission is granted to anyone to use this software for any purpose,
  including commercial applications, and to alter it and redistribute it
  freely, subject to the following restrictions:

  1. The origin of this software must not be misrepresented; you must not
     claim that you wrote the original software. If you use this software
     in a product, an acknowledgment in the product documentation would be
     appreciated but is not required.
  2. Altered source versions must be plainly marked as such, and must not be
     misrepresented as being the original software.
  3. This notice may not be removed or altered from any source distribution.

  Mark Adler    madler@alumni.caltech.edu
 */

/* Version History:
   1.0  26 Nov 2004  First version
   2.0  25 Apr 2008  Complete redesign for recovery of interrupted operations
                     Interface changed slightly in that now path is a prefix
                     Compression now occurs as needed during gzlog_write()
                     gzlog_write() now always leaves the log file as valid gzip
   2.1   8 Jul 2012  Fix argument checks in gzlog_compress() and gzlog_write()
   2.2  14 Aug 2012  Clean up signed comparisons
 */

/*
   The gzlog object allows writing short messages to a gzipped log file,
   opening the log file locked for small bursts, and then closing it.  The log
   object works by appending stored (uncompressed) data to the gzip file until
   1 MB has been accumulated.  At that time, the stored data is compressed, and
   replaces the uncompressed data in the file.  The log file is truncated to
   its new size at that time.  After each write operation, the log file is a
   valid gzip file that can decompressed to recover what was written.

   The gzlog operations can be interupted at any point due to an application or
   system crash, and the log file will be recovered the next time the log is
   opened with gzlog_open().
 */

/*
   gzlog provides a mechanism for frequently appending short strings to a gzip
   file that is efficient both in execution time and compression ratio.  The
   strategy is to write the short strings in an uncompressed form to the end of
   the gzip file, only compressing when the amount of uncompressed data has
   reached a given threshold.

   gzlog also provides protection against interruptions in the process due to
   system crashes.  The status of the operation is recorded in an extra field
   in the gzip file, and is only updated once the gzip file is brought to a
   valid state.  The last data to be appended or compressed is saved in an
   auxiliary file, so that if the operation is interrupted, it can be completed
   the next time an append operation is attempted.

   gzlog maintains another auxiliary file with the last 32K of data from the
   compressed portion, which is preloaded for the compression of the subsequent
   data.  This minimizes the impact to the compression ratio of appending.
 */

/*
   Operations Concept:

   Files (log name "foo"):
   foo.gz -- gzip file with the complete log
   foo.add -- last message to append or last data to compress
   foo.dict -- dictionary of the last 32K of data for next compression
   foo.temp -- temporary dictionary file for compression after this one
   foo.lock -- lock file for reading and writing the other files
   foo.repairs -- log file for log file recovery operations (not compressed)

   gzip file structure:
   - fixed-length (no file name) header with extra field (see below)
   - compressed data ending initially with empty stored block
   - uncompressed data filling out originally empty stored block and
     subsequent stored blocks as needed (16K max each)
   - gzip trailer
   - no junk at end (no other gzip streams)

   When appending data, the information in the first three items above plus the
   foo.add file are sufficient to recover an interrupted append operation.  The
   extra field has the necessary information to restore the start of the last
   stored block and determine where to append the data in the foo.add file, as
   well as the crc and length of the gzip data before the append operation.

   The foo.add file is created before the gzip file is marked for append, and
   deleted after the gzip file is marked as complete.  So if the append
   operation is interrupted, the data to add will still be there.  If due to
   some external force, the foo.add file gets deleted between when the append
   operation was interrupted and when recovery is attempted, the gzip file will
   still be restored, but without the appended data.

   When compressing data, the information in the first two items above plus the
   foo.add file are sufficient to recover an interrupted compress operation.
   The extra field has the necessary information to find the end of the
   compressed data, and contains both the crc and length of just the compressed
   data and of the complete set of data including the contents of the foo.add
   file.

   Again, the foo.add file is maintained during the compress operation in case
   of an interruption.  If in the unlikely event the foo.add file with the data
   to be compressed is missing due to some external force, a gzip file with
   just the previous compressed data will be reconstructed.  In this case, all
   of the data that was to be compressed is lost (approximately one megabyte).
   This will not occur if all that happened was an interruption of the compress
   operation.

   The third state that is marked is the replacement of the old dictionary with
   the new dictionary after a compress operation.  Once compression is
   complete, the gzip file is marked as being in the replace state.  This
   completes the gzip file, so an interrupt after being so marked does not
   result in recompression.  Then the dictionary file is replaced, and the gzip
   file is marked as completed.  This state prevents the possibility of
   restarting compression with the wrong dictionary file.

   All three operations are wrapped by a lock/unlock procedure.  In order to
   gain exclusive access to the log files, first a foo.lock file must be
   exclusively created.  When all operations are complete, the lock is
   released by deleting the foo.lock file.  If when attempting to create the
   lock file, it already exists and the modify time of the lock file is more
   than five minutes old (set by the PATIENCE define below), then the old
   lock file is considered stale and deleted, and the exclusive creation of
   the lock file is retried.  To assure that there are no false assessments
   of the staleness of the lock file, the operations periodically touch the
   lock file to update the modified date.

   Following is the definition of the extra field with all of the information
   required to enable the above append and compress operations and their
   recovery if interrupted.  Multi-byte values are stored little endian
   (consistent with the gzip format).  File pointers are eight bytes long.
   The crc's and lengths for the gzip trailer are four bytes long.  (Note that
   the length at the end of a gzip file is used for error checking only, and
   for large files is actually the length modulo 2^32.)  The stored block
   length is two bytes long.  The gzip extra field two-byte identification is
   "ap" for append.  It is assumed that writing the extra field to the file is
   an "atomic" operation.  That is, either all of the extra field is written
   to the file, or none of it is, if the operation is interrupted right at the
   point of updating the extra field.  This is a reasonable assumption, since
   the extra field is within the first 52 bytes of the file, which is smaller
   than any expected block size for a mass storage device (usually 512 bytes or
   larger).

   Extra field (35 bytes):
   - Pointer to first stored block length -- this points to the two-byte length
     of the first stored block, which is followed by the two-byte, one's
     complement of that length.  The stored block length is preceded by the
     three-bit header of the stored block, which is the actual start of the
     stored block in the deflate format.  See the bit offset field below.
   - Pointer to the last stored block length.  This is the same as above, but
     for the last stored block of the uncompressed data in the gzip file.
     Initially this is the same as the first stored block length pointer.
     When the stored block gets to 16K (see the MAX_STORE define), then a new
     stored block as added, at which point the last stored block length pointer
     is different from the first stored block length pointer.  When they are
     different, the first bit of the last stored block header is eight bits, or
     one byte back from the block length.
   - Compressed data crc and length.  This is the crc and length of the data
     that is in the compressed portion of the deflate stream.  These are used
     only in the event that the foo.add file containing the data to compress is
     lost after a compress operation is interrupted.
   - Total data crc and length.  This is the crc and length of all of the data
     stored in the gzip file, compressed and uncompressed.  It is used to
     reconstruct the gzip trailer when compressing, as well as when recovering
     interrupted operations.
   - Final stored block length.  This is used to quickly find where to append,
     and allows the restoration of the original final stored block state when
     an append operation is interrupted.
   - First stored block start as the number of bits back from the final stored
     block first length byte.  This value is in the range of 3..10, and is
     stored as the low three bits of the final byte of the extra field after
     subtracting three (0..7).  This allows the last-block bit of the stored
     block header to be updated when a new stored block is added, for the case
     when the first stored block and the last stored block are the same.  (When
     they are different, the numbers of bits back is known to be eight.)  This
     also allows for new compressed data to be appended to the old compressed
     data in the compress operation, overwriting the previous first stored
     block, or for the compressed data to be terminated and a valid gzip file
     reconstructed on the off chance that a compression operation was
     interrupted and the data to compress in the foo.add file was deleted.
   - The operation in process.  This is the next two bits in the last byte (the
     bits under the mask 0x18).  The are interpreted as 0: nothing in process,
     1: append in process, 2: compress in process, 3: replace in process.
   - The top three bits of the last byte in the extra field are reserved and
     are currently set to zero.

   Main procedure:
   - Exclusively create the foo.lock file using the O_CREAT and O_EXCL modes of
     the system open() call.  If the modify time of an existing lock file is
     more than PATIENCE seconds old, then the lock file is deleted and the
     exclusive create is retried.
   - Load the extra field from the foo.gz file, and see if an operation was in
     progress but not completed.  If so, apply the recovery procedure below.
   - Perform the append procedure with the provided data.
   - If the uncompressed data in the foo.gz file is 1MB or more, apply the
     compress procedure.
   - Delete the foo.lock file.

   Append procedure:
   - Put what to append in the foo.add file so that the operation can be
     restarted if this procedure is interrupted.
   - Mark the foo.gz extra field with the append operation in progress.
   + Restore the original last-block bit and stored block length of the last
     stored block from the information in the extra field, in case a previous
     append operation was interrupted.
   - Append the provided data to the last stored block, creating new stored
     blocks as needed and updating the stored blocks last-block bits and
     lengths.
   - Update the crc and length with the new data, and write the gzip trailer.
   - Write over the extra field (with a single write operation) with the new
     pointers, lengths, and crc's, and mark the gzip file as not in process.
     Though there is still a foo.add file, it will be ignored since nothing
     is in process.  If a foo.add file is leftover from a previously
     completed operation, it is truncated when writing new data to it.
   - Delete the foo.add file.

   Compress and replace procedures:
   - Read all of the uncompressed data in the stored blocks in foo.gz and write
     it to foo.add.  Also write foo.temp with the last 32K of that data to
     provide a dictionary for the next invocation of this procedure.
   - Rewrite the extra field marking foo.gz with a compression in process.
   * If there is no data provided to compress (due to a missing foo.add file
     when recovering), reconstruct and truncate the foo.gz file to contain
     only the previous compressed data and proceed to the step after the next
     one.  Otherwise ...
   - Compress the data with the dictionary in foo.dict, and write to the
     foo.gz file starting at the bit immediately following the last previously
     compressed block.  If there is no foo.dict, proceed anyway with the
     compression at slightly reduced efficiency.  (For the foo.dict file to be
     missing requires some external failure beyond simply the interruption of
     a compress operation.)  During this process, the foo.lock file is
     periodically touched to assure that that file is not considered stale by
     another process before we're done.  The deflation is terminated with a
     non-last empty static block (10 bits long), that is then located and
     written over by a last-bit-set empty stored block.
   - Append the crc and length of the data in the gzip file (previously
     calculated during the append operations).
   - Write over the extra field with the updated stored block offsets, bits
     back, crc's, and lengths, and mark foo.gz as in process for a replacement
     of the dictionary.
   @ Delete the foo.add file.
   - Replace foo.dict with foo.temp.
   - Write over the extra field, marking foo.gz as complete.

   Recovery procedure:
   - If not a replace recovery, read in the foo.add file, and provide that data
     to the appropriate recovery below.  If there is no foo.add file, provide
     a zero data length to the recovery.  In that case, the append recovery
     restores the foo.gz to the previous compressed + uncompressed data state.
     For the the compress recovery, a missing foo.add file results in foo.gz
     being restored to the previous compressed-only data state.
   - Append recovery:
     - Pick up append at + step above
   - Compress recovery:
     - Pick up compress at * step above
   - Replace recovery:
     - Pick up compress at @ step above
   - Log the repair with a date stamp in foo.repairs
 */

use std::ffi::{CStr, OsStr, c_char, c_int, c_long, c_uint, c_ulong, c_void};
use std::fs::{File, OpenOptions, metadata, remove_file, rename};
use std::io::{ErrorKind, Read, Seek, SeekFrom, Write};
use std::os::fd::AsRawFd;
use std::os::unix::{ffi::OsStrExt, fs::MetadataExt, fs::OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::time::{Duration, SystemTime};
use z::zlib::*;

unsafe extern "C" {
    fn fsync(fd: c_int) -> c_int;
    fn ctime(clock: *const c_long) -> *const c_char;
}

/* gzlog object type */
pub type gzlog = c_void;

/* Macro for debugging to deterministically force recovery operations */
#[cfg(feature = "debug")]
pub static mut gzlog_bail: c_int = 0; /* which point to bail at (1..8) */
#[cfg(feature = "debug")]
pub static mut gzlog_count: c_int = -1; /* number of times through to wait */
#[cfg(feature = "debug")]
macro_rules! BAIL {
    ($n:expr) => {
        if $n == gzlog_bail {
            gzlog_count -= 1;
            if gzlog_count == -1 {
                std::panic::resume_unwind(Box::new(gzlog_bail));
            }
        }
    };
}
#[cfg(not(feature = "debug"))]
macro_rules! BAIL {
    ($n:expr) => {};
}

/* how old the lock file can be in seconds before considering it stale */
const PATIENCE: i64 = 300;

/* maximum stored block size in Kbytes -- must be in 1..63 */
const MAX_STORE: c_uint = 16;

/* number of stored Kbytes to trigger compression (must be >= 32 to allow
   dictionary construction, and <= 204 * MAX_STORE, in order for >> 10 to
   discard the stored block headers contribution of five bytes each) */
const TRIGGER: i64 = 1024;

/* size of a deflate dictionary (this cannot be changed) */
const DICT: usize = 32768;

/* values for the operation (2 bits) */
const NO_OP: c_int = 0;
const APPEND_OP: c_int = 1;
const COMPRESS_OP: c_int = 2;
const REPLACE_OP: c_int = 3;

/* functions to extract little-endian integers from an unsigned byte buffer */
fn PULL2(p: &[u8]) -> c_uint {
    u16::from_le_bytes(p[..2].try_into().unwrap()) as c_uint
}
fn PULL4(p: &[u8]) -> c_ulong {
    u32::from_le_bytes(p[..4].try_into().unwrap()) as c_ulong
}
fn PULL8(p: &[u8]) -> i64 {
    i64::from_le_bytes(p[..8].try_into().unwrap())
}

/* functions to store integers into a byte buffer in little-endian order */
fn PUT2(p: &mut [u8], a: c_uint) {
    p[..2].copy_from_slice(&(a as u16).to_le_bytes());
}
fn PUT4(p: &mut [u8], a: c_ulong) {
    p[..4].copy_from_slice(&(a as u32).to_le_bytes());
}
fn PUT8(p: &mut [u8], a: i64) {
    p[..8].copy_from_slice(&a.to_le_bytes());
}

/* internal structure for log information */
const LOGID: &[u8; 4] = b"\x46\x1d\x7a\0"; /* should be three non-zero characters */
struct log {
    id: [u8; 4],      /* contains LOGID to detect inadvertent overwrites */
    fd: Option<File>, /* file descriptor for .gz file, opened read/write */
    path: PathBuf,    /* path, e.g. "/var/log/foo" or "foo" */
    first: i64,       /* offset of first stored block first length byte */
    back: c_int,      /* location of first block id in bits back from first */
    stored: c_uint,   /* bytes currently in last stored block */
    last: i64,        /* offset of last stored block first length byte */
    ccrc: c_ulong,    /* crc of compressed data */
    clen: c_ulong,    /* length (modulo 2^32) of compressed data */
    tcrc: c_ulong,    /* crc of total data */
    tlen: c_ulong,    /* length (modulo 2^32) of total data */
    lock: i64,        /* last modify time of our lock file */
}

impl log {
    /* the path with a suffix such as ".gz" */
    fn name(&self, suffix: &str) -> PathBuf {
        let mut path = self.path.clone().into_os_string();
        path.push(suffix);
        path.into()
    }
}

/* gzip header for gzlog */
static log_gzhead: [u8; HEAD] = [
    0x1f, 0x8b,                 /* magic gzip id */
    8,                          /* compression method is deflate */
    4,                          /* there is an extra field (no file name) */
    0, 0, 0, 0,                 /* no modification time provided */
    0, 0xff,                    /* no extra flags, no OS specified */
    39, 0, b'a', b'p', 35, 0,   /* extra field with "ap" subfield */
                                /* 35 is EXTRA, 39 is EXTRA + 4 */
];

const HEAD: usize = 16;

/* initial gzip extra field content (52 == HEAD + EXTRA + 1) */
static log_gzext: [u8; EXTRA] = [
    52, 0, 0, 0, 0, 0, 0, 0,    /* offset of first stored block length */
    52, 0, 0, 0, 0, 0, 0, 0,    /* offset of last stored block length */
    0, 0, 0, 0, 0, 0, 0, 0,     /* compressed data crc and length */
    0, 0, 0, 0, 0, 0, 0, 0,     /* total data crc and length */
    0, 0,                       /* final stored block data length */
    5,                          /* op is NO_OP, last bit 8 bits back */
];

const EXTRA: usize = 35;

/* initial gzip data and trailer */
static log_gzbody: [u8; BODY] = [
    1, 0, 0, 0xff, 0xff,        /* empty stored block (last) */
    0, 0, 0, 0,                 /* crc */
    0, 0, 0, 0,                 /* uncompressed length */
];

const BODY: usize = 13;

fn lseek(fd: &Option<File>, to: SeekFrom) -> i64 {
    fd.as_ref().and_then(|mut fd| fd.seek(to).ok()).map_or(-1, |at| at as i64)
}

fn write(fd: &Option<File>, buf: &[u8]) -> bool {
    fd.as_ref().is_some_and(|mut fd| matches!(fd.write(buf), Ok(n) if n == buf.len()))
}

fn read(fd: &Option<File>, buf: &mut [u8]) -> bool {
    fd.as_ref().is_some_and(|mut fd| matches!(fd.read(buf), Ok(n) if n == buf.len()))
}

/* write a new file with this content */
fn create(path: &Path, data: &[u8]) -> bool {
    let fd = OpenOptions::new().write(true).create(true).truncate(true).mode(0o644).open(path).ok();
    fd.is_some() && write(&fd, data)
}

fn time() -> i64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |t| t.as_secs() as i64)
}

/* Exclusively create foo.lock in order to negotiate exclusive access to the
   foo.* files.  If the modify time of an existing lock file is greater than
   PATIENCE seconds in the past, then consider the lock file to have been
   abandoned, delete it, and try the exclusive create again.  Save the lock
   file modify time for verification of ownership.  Return 0 on success, or -1
   on failure, usually due to an access restriction or invalid path.  Note that
   if stat() or unlink() fails, it may be due to another process noticing the
   abandoned lock file a smidge sooner and deleting it, so those are not
   flagged as an error. */
fn log_lock(log: &mut log) -> c_int {
    let path = log.name(".lock");
    while let Err(err) = OpenOptions::new().write(true).create_new(true).mode(0o644).open(&path) {
        if err.kind() != ErrorKind::AlreadyExists {
            return -1;
        }
        if metadata(&path).is_ok_and(|st| time() - st.mtime() > PATIENCE) {
            let _ = remove_file(&path);
            continue;
        }
        std::thread::sleep(Duration::from_secs(2)); /* relinquish the CPU for two seconds while waiting */
    }
    if let Ok(st) = metadata(&path) {
        log.lock = st.mtime();
    }
    0
}

/* Update the modify time of the lock file to now, in order to prevent another
   task from thinking that the lock is stale.  Save the lock file modify time
   for verification of ownership. */
fn log_touch(log: &mut log) {
    let path = log.name(".lock");
    if let Ok(file) = File::open(&path) {
        let _ = file.set_modified(SystemTime::now());
    }
    if let Ok(st) = metadata(&path) {
        log.lock = st.mtime();
    }
}

/* Check the log file modify time against what is expected.  Return true if
   this is not our lock.  If it is our lock, touch it to keep it. */
fn log_check(log: &mut log) -> bool {
    if !metadata(log.name(".lock")).is_ok_and(|st| st.mtime() == log.lock) {
        return true;
    }
    log_touch(log);
    false
}

/* Unlock a previously acquired lock, but only if it's ours. */
fn log_unlock(log: &mut log) {
    if log_check(log) {
        return;
    }
    let _ = remove_file(log.name(".lock"));
    log.lock = 0;
}

/* Check the gzip header and read in the extra field, filling in the values in
   the log structure.  Return op on success or -1 if the gzip header was not as
   expected.  op is the current operation in progress last written to the extra
   field.  This assumes that the gzip file has already been opened, with the
   file descriptor log->fd. */
fn log_head(log: &mut log) -> c_int {
    let op: c_int;
    let mut buf = [0u8; HEAD + EXTRA];

    if lseek(&log.fd, SeekFrom::Start(0)) < 0 ||
        !read(&log.fd, &mut buf) ||
        buf[..HEAD] != log_gzhead {
        return -1;
    }
    log.first = PULL8(&buf[HEAD..]);
    log.last = PULL8(&buf[HEAD + 8..]);
    log.ccrc = PULL4(&buf[HEAD + 16..]);
    log.clen = PULL4(&buf[HEAD + 20..]);
    log.tcrc = PULL4(&buf[HEAD + 24..]);
    log.tlen = PULL4(&buf[HEAD + 28..]);
    log.stored = PULL2(&buf[HEAD + 32..]);
    log.back = 3 + (buf[HEAD + 34] & 7) as c_int;
    op = (buf[HEAD + 34] >> 3) as c_int & 3;
    op
}

/* Write over the extra field contents, marking the operation as op.  Use fsync
   to assure that the device is written to, and in the requested order.  This
   operation, and only this operation, is assumed to be atomic in order to
   assure that the log is recoverable in the event of an interruption at any
   point in the process.  Return -1 if the write to foo.gz failed. */
unsafe fn log_mark(log: &mut log, op: c_int) -> c_int {
    let ret: c_int;
    let mut ext = [0u8; EXTRA];
    let fd = log.fd.as_ref().map_or(-1, |fd| fd.as_raw_fd());

    PUT8(&mut ext, log.first);
    PUT8(&mut ext[8..], log.last);
    PUT4(&mut ext[16..], log.ccrc);
    PUT4(&mut ext[20..], log.clen);
    PUT4(&mut ext[24..], log.tcrc);
    PUT4(&mut ext[28..], log.tlen);
    PUT2(&mut ext[32..], log.stored);
    ext[34] = (log.back - 3 + (op << 3)) as u8;
    fsync(fd);
    ret = if lseek(&log.fd, SeekFrom::Start(HEAD as u64)) < 0 ||
        !write(&log.fd, &ext) { -1 } else { 0 };
    fsync(fd);
    ret
}

/* Rewrite the last block header bits and subsequent zero bits to get to a byte
   boundary, setting the last block bit if last is true, and then write the
   remainder of the stored block header (length and one's complement).  Leave
   the file pointer after the end of the last stored block data.  Return -1 if
   there is a read or write failure on the foo.gz file */
fn log_last(log: &mut log, last: bool) -> c_int {
    let (back, len, mask): (c_int, usize, u8);
    let mut buf = [0u8; 6];

    /* determine the locations of the bytes and bits to modify */
    back = if log.last == log.first { log.back } else { 8 };
    len = if back > 8 { 2 } else { 1 }; /* bytes back from log->last */
    mask = 0x80 >> ((back - 1) & 7);    /* mask for block last-bit */

    /* get the byte to modify (one or two back) into buf[0] -- don't need to
           read the byte if the last-bit is eight bits back, since in that case
           the entire byte will be modified */
    buf[0] = 0;
    if back != 8 && (lseek(&log.fd, SeekFrom::Start((log.last - len as i64) as u64)) < 0 ||
                     !read(&log.fd, &mut buf[..1])) {
        return -1;
    }

    /* change the last-bit of the last stored block as requested -- note
           that all bits above the last-bit are set to zero, per the type bits
           of a stored block being 00 and per the convention that the bits to
           bring the stream to a byte boundary are also zeros */
    buf[1] = 0;
    buf[2 - len] = (buf[0] & (mask - 1)) + (if last { mask } else { 0 });

    /* write the modified stored block header and lengths, move the file
       pointer to after the last stored block data */
    PUT2(&mut buf[2..], log.stored);
    PUT2(&mut buf[4..], log.stored ^ 0xffff);
    if lseek(&log.fd, SeekFrom::Start((log.last - len as i64) as u64)) < 0 ||
        !write(&log.fd, &buf[2 - len..]) ||
        lseek(&log.fd, SeekFrom::Current(log.stored as i64)) < 0 { -1 } else { 0 }
}

/* Append len bytes from data to the locked and open log file.  len may be zero
   if recovering and no .add file was found.  In that case, the previous state
   of the foo.gz file is restored.  The data is appended uncompressed in
   deflate stored blocks.  Return -1 if there was an error reading or writing
   the foo.gz file. */
unsafe fn log_append(log: &mut log, mut data: &[u8]) -> c_int {
    let mut put: c_uint;
    let end: i64;
    let mut buf = [0u8; 8];

    /* set the last block last-bit and length, in case recovering an
       interrupted append, then position the file pointer to append to the
       block */
    if log_last(log, true) != 0 {
        return -1;
    }

    /* append, adding stored blocks and updating the offset of the last stored
       block as needed, and update the total crc and length */
    while !data.is_empty() {
        /* append as much as we can to the last block */
        put = (MAX_STORE << 10) - log.stored;
        if put as usize > data.len() {
            put = data.len() as c_uint;
        }
        if put != 0 {
            if !write(&log.fd, &data[..put as usize]) {
                return -1;
            }
            BAIL!(1);
            log.tcrc = crc32(log.tcrc, data.as_ptr(), put);
            log.tlen = log.tlen.wrapping_add(put as c_ulong);
            log.stored += put;
            data = &data[put as usize..];
        }

        /* if we need to, add a new empty stored block */
        if !data.is_empty() {
            /* mark current block as not last */
            if log_last(log, false) != 0 {
                return -1;
            }

            /* point to new, empty stored block */
            log.last += 4 + log.stored as i64 + 1;
            log.stored = 0;
        }

        /* mark last block as last, update its length */
        if log_last(log, true) != 0 {
            return -1;
        }
        BAIL!(2);
    }

    /* write the new crc and length trailer, and truncate just in case (could
       be recovering from partial append with a missing foo.add file) */
    PUT4(&mut buf, log.tcrc);
    PUT4(&mut buf[4..], log.tlen);
    if !write(&log.fd, &buf) {
        return -1;
    }
    end = lseek(&log.fd, SeekFrom::Current(0));
    if end < 0 || log.fd.as_ref().unwrap().set_len(end as u64).is_err() {
        return -1;
    }

    /* write the extra field, marking the log file as done, delete .add file */
    if log_mark(log, NO_OP) != 0 {
        return -1;
    }
    let _ = remove_file(log.name(".add")); /* ignore error, since may not exist */
    0
}

/* Replace the foo.dict file with the foo.temp file.  Also delete the foo.add
   file, since the compress operation may have been interrupted before that was
   done.  Returns 1 if memory could not be allocated, or -1 if reading or
   writing foo.gz fails, or if the rename fails for some reason other than
   foo.temp not existing.  foo.temp not existing is a permitted error, since
   the replace operation may have been interrupted after the rename is done,
   but before foo.gz is marked as complete. */
unsafe fn log_replace(log: &mut log) -> c_int {
    /* delete foo.add file */
    let _ = remove_file(log.name(".add")); /* ignore error, since may not exist */
    BAIL!(3);

    /* rename foo.name to foo.dict, replacing foo.dict if it exists */
    if let Err(err) = rename(log.name(".temp"), log.name(".dict")) {
        if err.kind() != ErrorKind::NotFound {
            return -1;
        }
    }
    BAIL!(4);

    /* mark the foo.gz file as done */
    log_mark(log, NO_OP)
}

/* Compress the len bytes at data and append the compressed data to the
   foo.gz deflate data immediately after the previous compressed data.  This
   overwrites the previous uncompressed data, which was stored in foo.add
   and is the data provided in data[0..len-1].  If this operation is
   interrupted, it picks up at the start of this routine, with the foo.add
   file read in again.  If there is no data to compress (len == 0), then we
   simply terminate the foo.gz file after the previously compressed data,
   appending a final empty stored block and the gzip trailer.  Return -1 if
   reading or writing the log.gz file failed, or -2 if there was a memory
   allocation failure. */
unsafe fn log_compress(log: &mut log, data: &mut [u8]) -> c_int {
    let (mut got, max): (usize, usize);
    let end: i64;
    let mut strm: z_stream = std::mem::zeroed();
    let mut buf = [0u8; DICT];
    let mut len = data.len();

    /* compress and append compressed data */
    if len != 0 {
        /* set up for deflate, allocating memory */
        strm.zalloc = None;
        strm.zfree = None;
        strm.opaque = null_mut();
        if deflateInit2(&mut strm, Z_DEFAULT_COMPRESSION, Z_DEFLATED, -15, 8,
                        Z_DEFAULT_STRATEGY) != Z_OK {
            return -2;
        }

        /* read in dictionary (last 32K of data that was compressed) */
        if let Ok(mut fd) = File::open(log.name(".dict")) {
            let dict = match fd.read(&mut buf) {
                Ok(dict) => dict,
                Err(_) => {
                    deflateEnd(&mut strm);
                    return -1;
                }
            };
            if dict != 0 {
                deflateSetDictionary(&mut strm, buf.as_ptr(), dict as uInt);
            }
        }
        log_touch(log);

        /* prime deflate with last bits of previous block, position write
           pointer to write those bits and overwrite what follows */
        if lseek(&log.fd, SeekFrom::Start((log.first - (if log.back > 8 { 2 } else { 1 })) as u64)) < 0 ||
            !read(&log.fd, &mut buf[..1]) || lseek(&log.fd, SeekFrom::Current(-1)) < 0 {
            deflateEnd(&mut strm);
            return -1;
        }
        deflatePrime(&mut strm, (8 - log.back) & 7, buf[0] as c_int);

        /* compress, finishing with a partial non-last empty static block */
        strm.next_in = data.as_mut_ptr();
        max = (c_uint::MAX as usize >> 1) + 1; /* in case int smaller than size_t */
        loop {
            strm.avail_in = len.min(max) as uInt;
            len -= strm.avail_in as usize;
            loop {
                strm.avail_out = DICT as uInt;
                strm.next_out = buf.as_mut_ptr();
                deflate(&mut strm, if len != 0 { Z_NO_FLUSH } else { Z_PARTIAL_FLUSH });
                got = DICT - strm.avail_out as usize;
                if got != 0 && !write(&log.fd, &buf[..got]) {
                    deflateEnd(&mut strm);
                    return -1;
                }
                log_touch(log);
                if strm.avail_out != 0 {
                    break;
                }
            }
            if len == 0 {
                break;
            }
        }
        deflateEnd(&mut strm);
        BAIL!(5);

        /* find start of empty static block -- scanning backwards the first one
                   bit is the second bit of the block, if the last byte is zero, then
                   we know the byte before that has a one in the top bit, since an
                   empty static block is ten bits long */
        log.first = lseek(&log.fd, SeekFrom::Current(-1));
        if log.first < 0 ||
            !read(&log.fd, &mut buf[..1]) {
            return -1;
        }
        log.first += 1;
        if buf[0] != 0 {
            log.back = 2 + buf[0].leading_zeros() as c_int;
        } else {
            log.back = 10;
        }

        /* update compressed crc and length */
        log.ccrc = log.tcrc;
        log.clen = log.tlen;
    } else {
        /* no data to compress -- fix up existing gzip stream */
        log.tcrc = log.ccrc;
        log.tlen = log.clen;
    }

    /* complete and truncate gzip stream */
    log.last = log.first;
    log.stored = 0;
    PUT4(&mut buf, log.tcrc);
    PUT4(&mut buf[4..], log.tlen);
    if log_last(log, true) != 0 || !write(&log.fd, &buf[..8]) {
        return -1;
    }
    end = lseek(&log.fd, SeekFrom::Current(0));
    if end < 0 || log.fd.as_ref().unwrap().set_len(end as u64).is_err() {
        return -1;
    }
    BAIL!(6);

    /* mark as being in the replace operation */
    if log_mark(log, REPLACE_OP) != 0 {
        return -1;
    }

    /* execute the replace operation and mark the file as done */
    log_replace(log)
}

/* log a repair record to the .repairs file */
unsafe fn log_log(log: &mut log, op: c_int, record: &str) {
    let now = time();
    let Ok(mut rec) = OpenOptions::new().append(true).create(true).open(log.name(".repairs")) else {
        return;
    };
    let date = CStr::from_ptr(ctime(&now)).to_string_lossy();
    let _ = write!(rec, "{:.24} {} recovery: {record}\n", date, if op == APPEND_OP {
        "append"
    } else if op == COMPRESS_OP {
        "compress"
    } else {
        "replace"
    });
}

/* Recover the interrupted operation op.  First read foo.add for recovering an
   append or compress operation.  Return -1 if there was an error reading or
   writing foo.gz or reading an existing foo.add, or -2 if there was a memory
   allocation failure. */
unsafe fn log_recover(log: &mut log, op: c_int) -> c_int {
    let mut ret: c_int = 0;
    let mut data: Vec<u8> = Vec::new();

    /* log recovery */
    log_log(log, op, "start");

    /* load foo.add file if expected and present */
    if op == APPEND_OP || op == COMPRESS_OP {
        let path = log.name(".add");
        let len = metadata(&path).map_or(0, |st| st.len() as usize);
        if len != 0 {
            if data.try_reserve_exact(len).is_err() {
                log_log(log, op, "allocation failure");
                return -2;
            }
            data.resize(len, 0);
            if !read(&File::open(&path).ok(), &mut data) {
                log_log(log, op, ".add file read failure");
                return -1;
            }
            log_log(log, op, "loaded .add file");
        } else {
            log_log(log, op, "missing .add file!");
        }
    }

    /* recover the interrupted operation */
    match op {
        APPEND_OP => ret = log_append(log, &data),
        COMPRESS_OP => ret = log_compress(log, &mut data),
        REPLACE_OP => ret = log_replace(log),
        _ => {}
    }

    /* log status */
    log_log(log, op, if ret != 0 { "failure" } else { "complete" });
    ret
}

/* Close the foo.gz file (if open) and release the lock. */
fn log_close(log: &mut log) {
    log.fd = None;
    log_unlock(log);
}

/* Open foo.gz, verify the header, and load the extra field contents, after
   first creating the foo.lock file to gain exclusive access to the foo.*
   files.  If foo.gz does not exist or is empty, then write the initial header,
   extra, and body content of an empty foo.gz log file.  If there is an error
   creating the lock file due to access restrictions, or an error reading or
   writing the foo.gz file, or if the foo.gz file is not a proper log file for
   this object (e.g. not a gzip file or does not contain the expected extra
   field), then return true.  If there is an error, the lock is released.
   Otherwise, the lock is left in place. */
unsafe fn log_open(log: &mut log) -> c_int {
    let op: c_int;

    /* release open file resource if left over -- can occur if lock lost
       between gzlog_open() and gzlog_write() */
    log.fd = None;

    /* negotiate exclusive access */
    if log_lock(log) < 0 {
        return -1;
    }

    /* open the log file, foo.gz */
    log.fd = OpenOptions::new().read(true).write(true).create(true).truncate(false).mode(0o644).open(log.name(".gz")).ok();
    if log.fd.is_none() {
        log_close(log);
        return -1;
    }

    /* if new, initialize foo.gz with an empty log, delete old dictionary */
    if lseek(&log.fd, SeekFrom::End(0)) == 0 {
        if !write(&log.fd, &log_gzhead) ||
            !write(&log.fd, &log_gzext) ||
            !write(&log.fd, &log_gzbody) {
            log_close(log);
            return -1;
        }
        let _ = remove_file(log.name(".dict"));
    }

    /* verify log file and load extra field information */
    op = log_head(log);
    if op < 0 {
        log_close(log);
        return -1;
    }

    /* check for interrupted process and if so, recover */
    if op != NO_OP && log_recover(log, op) != 0 {
        log_close(log);
        return -1;
    }

    /* touch the lock file to prevent another process from grabbing it */
    log_touch(log);
    0
}

/* Open a gzlog object, creating the log file if it does not exist.  Return
   NULL on error.  Note that gzlog_open() could take a while to complete if it
   has to wait to verify that a lock is stale (possibly for five minutes), or
   if there is significant contention with other instantiations of this object
   when locking the resource.  path is the prefix of the file names created by
   this object.  If path is "foo", then the log file will be "foo.gz", and
   other auxiliary files will be created and destroyed during the process:
   "foo.dict" for a compression dictionary, "foo.temp" for a temporary (next)
   dictionary, "foo.add" for data being added or compressed, "foo.lock" for the
   lock file, and "foo.repairs" to log recovery operations performed due to
   interrupted gzlog operations.  A gzlog_open() followed by a gzlog_close()
   will recover a previously interrupted operation, if any. */
pub unsafe fn gzlog_open(path: *const c_char) -> *mut gzlog {
    /* check arguments */
    if path.is_null() || *path == 0 {
        return null_mut();
    }

    /* allocate and initialize log structure */
    let path = OsStr::from_bytes(CStr::from_ptr(path).to_bytes()).into();
    let mut log = Box::new(log { id: *LOGID, fd: None, path, first: 0, back: 0, stored: 0, last: 0,
                                 ccrc: 0, clen: 0, tcrc: 0, tlen: 0, lock: 0 });

    /* gain exclusive access and verify log file -- may perform a
       recovery operation if needed */
    if log_open(&mut log) != 0 {
        return null_mut();
    }

    /* return pointer to log structure */
    Box::into_raw(log) as *mut gzlog
}

/* Force compression of any uncompressed data in the log.  This should be used
   sparingly, if at all.  The main application would be when a log file will
   not be appended to again.  If this is used to compress frequently while
   appending, it will both significantly increase the execution time and
   reduce the compression ratio.  The return codes are the same as for
   gzlog_write(). */

/* gzlog_compress() return values:
    0: all good
   -1: file i/o error (usually access issue)
   -2: memory allocation failure
   -3: invalid log pointer argument */
pub unsafe fn gzlog_compress(logd: *mut gzlog) -> c_int {
    let mut block: usize;
    let (len, mut next): (usize, usize);
    let mut data: Vec<u8> = Vec::new();
    let mut buf = [0u8; 5];

    /* check arguments */
    let log = logd as *mut log;
    if log.is_null() || (*log).id != *LOGID {
        return -3;
    }
    let log = &mut *log;

    /* see if we lost the lock -- if so get it again and reload the extra
           field information (it probably changed), recover last operation if
           necessary */
    if log_check(log) && log_open(log) != 0 {
        return -1;
    }

    /* create space for uncompressed data */
    len = ((log.last - log.first) as usize & !((1 << 10) - 1)) +
        log.stored as usize;
    if data.try_reserve_exact(len).is_err() {
        return -2;
    }
    data.resize(len, 0);

    /* read in the uncompressed data */
    if lseek(&log.fd, SeekFrom::Start((log.first - 1) as u64)) < 0 {
        return -1;
    }
    next = 0;
    while next < len {
        if !read(&log.fd, &mut buf) {
            break;
        }
        block = PULL2(&buf[1..]) as usize;
        if next + block > len ||
            !read(&log.fd, &mut data[next..next + block]) {
            break;
        }
        next += block;
    }
    if lseek(&log.fd, SeekFrom::Current(0)) != log.last + 4 + log.stored as i64 {
        return -1;
    }
    log_touch(log);

    /* write the uncompressed data to the .add file */
    if !create(&log.name(".add"), &data) {
        return -1;
    }
    log_touch(log);

    /* write the dictionary for the next compress to the .temp file */
    next = if DICT > len { len } else { DICT };
    if !create(&log.name(".temp"), &data[len - next..]) {
        return -1;
    }
    log_touch(log);

    /* roll back to compressed data, mark the compress in progress */
    log.last = log.first;
    log.stored = 0;
    if log_mark(log, COMPRESS_OP) != 0 {
        return -1;
    }
    BAIL!(7);

    /* compress and append the data (clears mark) */
    log_compress(log, &mut data)
}

/* Write to a gzlog object.  Return zero on success, -1 if there is a file i/o
   error on any of the gzlog files (this should not happen if gzlog_open()
   succeeded, unless the device has run out of space or leftover auxiliary
   files have permissions or ownership that prevent their use), -2 if there is
   a memory allocation failure, or -3 if the log argument is invalid (e.g. if
   it was not created by gzlog_open()).  This function will write data to the
   file uncompressed, until 1 MB has been accumulated, at which time that data
   will be compressed.  The log file will be a valid gzip file upon successful
   return. */

/* gzlog_write() return values:
    0: all good
   -1: file i/o error (usually access issue)
   -2: memory allocation failure
   -3: invalid log pointer argument */
pub unsafe fn gzlog_write(logd: *mut gzlog, data: *const c_void, len: usize) -> c_int {
    /* check arguments */
    let log = logd as *mut log;
    if log.is_null() || (*log).id != *LOGID {
        return -3;
    }
    if data.is_null() || len == 0 {
        return 0;
    }
    let log = &mut *log;
    let data = std::slice::from_raw_parts(data as *const u8, len);

    /* see if we lost the lock -- if so get it again and reload the extra
           field information (it probably changed), recover last operation if
           necessary */
    if log_check(log) && log_open(log) != 0 {
        return -1;
    }

    /* create and write .add file */
    if !create(&log.name(".add"), data) {
        return -1;
    }
    log_touch(log);

    /* mark log file with append in progress */
    if log_mark(log, APPEND_OP) != 0 {
        return -1;
    }
    BAIL!(8);

    /* append data (clears mark) */
    if log_append(log, data) != 0 {
        return -1;
    }

    /* check to see if it's time to compress -- if not, then done */
    if ((log.last - log.first) >> 10) + ((log.stored >> 10) as i64) < TRIGGER {
        return 0;
    }

    /* time to compress */
    gzlog_compress(logd)
}

/* Close a gzlog object.  Return zero on success, -3 if the log argument is
   invalid.  The log object is freed, and so cannot be referenced again. */

/* gzlog_close() return values:
    0: ok
   -3: invalid log pointer argument */
pub unsafe fn gzlog_close(logd: *mut gzlog) -> c_int {
    /* check arguments */
    let log = logd as *mut log;
    if log.is_null() || (*log).id != *LOGID {
        return -3;
    }

    /* close the log file and release the lock */
    log_close(&mut *log);

    /* free structure and return */
    (*log).id = *b"bad\0";
    drop(Box::from_raw(log));
    0
}
