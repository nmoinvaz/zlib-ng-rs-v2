/* Test deflate() on concurrently modified next_in.
 *
 * Plain zlib does not document that this is supported, but in practice it tolerates this, and QEMU live migration is
 * known to rely on this. Make sure zlib-ng tolerates this as well.
 */

use std::ffi::c_int;
use std::mem::zeroed;
use std::slice;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering::SeqCst};
use std::thread::{JoinHandle, spawn};
use std::time::{Duration, Instant};
use z::zlib::*;

const BUF_SIZE: usize = 8 * 1024;
const ZBUF_SIZE: usize = 4 * 1024;

static mut buf: [u8; BUF_SIZE] = [0; BUF_SIZE];
static mut zbuf: [u8; ZBUF_SIZE] = [0; ZBUF_SIZE];
static mut tmp: [u8; BUF_SIZE] = [0; BUF_SIZE];

mod State {
    pub const PAUSED: u8 = 0;
    pub const RUNNING: u8 = 1;
    pub const STOPPED: u8 = 2;
}

struct States {
    state: AtomicU8,
    target_state: AtomicU8,
}

/* Thread that increments all bytes in buf by 1. */
struct Mutator {
    m_states: Arc<States>,
    m_thread: Option<JoinHandle<()>>,
}

impl Mutator {
    fn new() -> Mutator {
        let m_states = Arc::new(States { state: AtomicU8::new(State::PAUSED), target_state: AtomicU8::new(State::PAUSED) });
        let states = m_states.clone();
        Mutator { m_states, m_thread: Some(spawn(move || Mutator::run(&states))) }
    }

    fn pause(&self) {
        self.transition(State::PAUSED);
    }

    fn resume(&self) {
        self.transition(State::RUNNING);
    }

    fn run(states: &States) {
        loop {
            states.state.store(states.target_state.load(SeqCst), SeqCst);
            if states.state.load(SeqCst) == State::PAUSED {
                continue;
            }
            if states.state.load(SeqCst) == State::STOPPED {
                break;
            }
            for i in 0..BUF_SIZE {
                unsafe { buf[i] = buf[i].wrapping_add(1) };
            }
        }
    }

    fn transition(&self, target_state: u8) {
        self.m_states.target_state.store(target_state, SeqCst);
        while self.m_states.state.load(SeqCst) != target_state {
        }
    }
}

impl Drop for Mutator {
    fn drop(&mut self) {
        self.transition(State::STOPPED);
        self.m_thread.take().unwrap().join().unwrap();
    }
}

#[test]
fn deflate_concurrency() {
    if cfg!(feature = "s390_dfltcc_deflate") {
        eprintln!("Known to be broken with S390_DFLTCC_DEFLATE");
        return;
    }

    unsafe {
        /* Create reusable mutator and streams. */
        let mutator = Mutator::new();

        let mut dstrm: z_stream = zeroed();
        let mut err: c_int = deflateInit2(&mut dstrm, Z_BEST_SPEED, Z_DEFLATED, -15, 8, Z_DEFAULT_STRATEGY);
        assert_eq!(Z_OK, err);

        let mut istrm: z_stream = zeroed();
        err = inflateInit2(&mut istrm, -15);
        assert_eq!(Z_OK, err);

        /* Iterate for a certain amount of time. */
        let deadline = Instant::now() + Duration::from_secs(1);
        while Instant::now() < deadline {
            /* Start each iteration with a fresh stream state. */
            err = deflateReset(&mut dstrm);
            assert_eq!(Z_OK, err);

            err = inflateReset(&mut istrm);
            assert_eq!(Z_OK, err);

            /* Mutate and compress the first half of buf concurrently.
             * Decompress and throw away the results, which are unpredictable.
             */
            mutator.resume();
            dstrm.next_in = &raw const buf as *const u8;
            dstrm.avail_in = (BUF_SIZE / 2) as _;
            while dstrm.avail_in > 0 {
                dstrm.next_out = &raw mut zbuf as *mut u8;
                dstrm.avail_out = ZBUF_SIZE as _;
                err = deflate(&mut dstrm, Z_NO_FLUSH);
                assert_eq!(Z_OK, err);
                istrm.next_in = &raw const zbuf as *const u8;
                istrm.avail_in = ZBUF_SIZE as u32 - dstrm.avail_out;
                while istrm.avail_in > 0 {
                    istrm.next_out = &raw mut tmp as *mut u8;
                    istrm.avail_out = BUF_SIZE as _;
                    err = inflate(&mut istrm, Z_NO_FLUSH);
                    assert_eq!(Z_OK, err);
                }
            }

            /* Stop mutation and compress the second half of buf.
             * Decompress and check that the result matches.
             */
            mutator.pause();
            dstrm.next_in = (&raw const buf as *const u8).add(BUF_SIZE / 2);
            dstrm.avail_in = (BUF_SIZE - BUF_SIZE / 2) as _;
            while dstrm.avail_in > 0 {
                dstrm.next_out = &raw mut zbuf as *mut u8;
                dstrm.avail_out = ZBUF_SIZE as _;
                err = deflate(&mut dstrm, Z_FINISH);
                if err == Z_STREAM_END {
                    assert_eq!(0, dstrm.avail_in);
                } else {
                    assert_eq!(Z_OK, err);
                }
                istrm.next_in = &raw const zbuf as *const u8;
                istrm.avail_in = ZBUF_SIZE as u32 - dstrm.avail_out;
                while istrm.avail_in > 0 {
                    let orig_total_out: usize = istrm.total_out as usize;
                    istrm.next_out = &raw mut tmp as *mut u8;
                    istrm.avail_out = BUF_SIZE as _;
                    err = inflate(&mut istrm, Z_NO_FLUSH);
                    if err == Z_STREAM_END {
                        assert_eq!(0, istrm.avail_in);
                    } else {
                        assert_eq!(Z_OK, err);
                    }
                    let concurrent_size: usize = BUF_SIZE - BUF_SIZE / 2;
                    if istrm.total_out as usize > concurrent_size {
                        let (tmp_offset, buf_offset, size): (usize, usize, usize);
                        if orig_total_out >= concurrent_size {
                            tmp_offset = 0;
                            buf_offset = orig_total_out - concurrent_size;
                            size = istrm.total_out as usize - orig_total_out;
                        } else {
                            tmp_offset = concurrent_size - orig_total_out;
                            buf_offset = 0;
                            size = istrm.total_out as usize - concurrent_size;
                        }
                        assert!(slice::from_raw_parts((&raw const tmp as *const u8).add(tmp_offset), size) ==
                                slice::from_raw_parts((&raw const buf as *const u8).add(BUF_SIZE / 2 + buf_offset), size));
                    }
                }
            }
        }

        err = inflateEnd(&mut istrm);
        assert_eq!(Z_OK, err);

        err = deflateEnd(&mut dstrm);
        assert_eq!(Z_OK, err);
    }
}
