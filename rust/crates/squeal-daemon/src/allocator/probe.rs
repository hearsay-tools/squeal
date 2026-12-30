//! Row 032-1245, never for a release: every live allocation with its stack, and how much of the
//! content is the same in several worktrees. `DIR/track` turns it on, `DIR/ask` holds a label.
#![allow(unsafe_code, clippy::all)]
use rusqlite::ffi as sq;
use std::alloc::{GlobalAlloc, Layout};
use std::cell::Cell;
use std::ffi::{c_int, c_void};
use std::fmt::Write as _;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, Ordering::*};
use tikv_jemalloc_ctl as ctl;
use tikv_jemallocator::Jemalloc;

const DIR: &str = "/home/runner/squeal-probe";
const SHARDS: usize = 1 << 10;
const PER: usize = 1 << 16;
const SLOTS: usize = SHARDS * PER;
const DEPTH: usize = 60;
const STACKS: usize = 1 << 18;

#[repr(C)]
#[derive(Clone, Copy)]
struct Slot {
    at: u64,
    size: u32,
    stack: u32,
}
#[repr(C)]
struct Stack {
    hash: AtomicU64,
    name: AtomicU32,
    depth: AtomicU32,
    live: AtomicI64,
    count: AtomicI64,
    peak: AtomicI64,
    frames: [AtomicU64; DEPTH],
}
#[repr(C)]
struct Shard {
    lock: AtomicBool,
    used: AtomicU32,
}
static ON: AtomicBool = AtomicBool::new(false);
static TABLE: AtomicU64 = AtomicU64::new(0);
static STACK: AtomicU64 = AtomicU64::new(0);
static LOCKS: [Shard; SHARDS] = [const { Shard { lock: AtomicBool::new(false), used: AtomicU32::new(0) } }; SHARDS];
static LIVE: AtomicI64 = AtomicI64::new(0);
static LOST: AtomicI64 = AtomicI64::new(0);
static NAMES: [[AtomicU64; 2]; 4096] = [const { [const { AtomicU64::new(0) }; 2] }; 4096];

std::thread_local! {
    static WHO: Cell<(u32, u32, u64)> = const { Cell::new((0, 0, 0)) };
}

fn mix(mut x: u64) -> u64 {
    x ^= x >> 32;
    x = x.wrapping_mul(0xd6e8_feb8_6659_fd93);
    x ^= x >> 29;
    x = x.wrapping_mul(0xd6e8_feb8_6659_fd93);
    x ^ (x >> 32)
}
unsafe fn map(bytes: usize) -> u64 {
    let p = unsafe {
        libc::mmap(null_mut(), bytes, libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_NORESERVE, -1, 0)
    };
    assert!(p != libc::MAP_FAILED);
    p as u64
}
fn stack(i: usize) -> &'static Stack {
    unsafe { &*((STACK.load(Relaxed) as *const Stack).add(i)) }
}
/// The thread's name as an index, and the end of its stack.
fn who() -> (u32, u64) {
    let (n, name, end) = WHO.try_with(Cell::get).unwrap_or((1, 0, 0));
    let n = n.wrapping_add(1);
    if !(n <= 2 || n == 32 || n == 1024 || n == 65536) {
        let _ = WHO.try_with(|w| w.set((n, name, end)));
        return (name, end);
    }
    let mut b = [0u64; 2];
    let mut end = end;
    unsafe {
        libc::prctl(libc::PR_GET_NAME, b.as_mut_ptr());
        if end == 0 {
            let mut attr: libc::pthread_attr_t = std::mem::zeroed();
            if libc::pthread_getattr_np(libc::pthread_self(), &mut attr) == 0 {
                let (mut p, mut s) = (null_mut::<c_void>(), 0usize);
                libc::pthread_attr_getstack(&attr, &mut p, &mut s);
                libc::pthread_attr_destroy(&mut attr);
                end = p as u64 + s as u64;
            }
        }
    }
    let mut i = (mix(b[0] ^ b[1].rotate_left(17)) % 4095) as usize + 1;
    loop {
        match NAMES[i][0].compare_exchange(0, b[0], AcqRel, Acquire) {
            Ok(_) => {
                NAMES[i][1].store(b[1], Release);
                break;
            }
            Err(x) if x == b[0] && NAMES[i][1].load(Acquire) == b[1] => break,
            Err(_) => i = i % 4095 + 1,
        }
    }
    let _ = WHO.try_with(|w| w.set((n, i as u32, end)));
    (i as u32, end)
}
#[inline(always)]
fn trace() -> u32 {
    let (name, end) = who();
    let mut frames = [0u64; DEPTH];
    let mut n = 0;
    unsafe {
        let mut fp: u64;
        std::arch::asm!("mov {}, rbp", out(reg) fp, options(nomem, nostack, preserves_flags));
        let mut low: u64;
        std::arch::asm!("mov {}, rsp", out(reg) low, options(nomem, nostack, preserves_flags));
        while n < DEPTH && fp >= low && fp & 7 == 0 && fp + 16 <= end {
            frames[n] = *((fp + 8) as *const u64);
            n += 1;
            low = fp + 16;
            fp = *(fp as *const u64);
        }
    }
    let mut h = mix(name as u64 + 1);
    for f in &frames[..n] {
        h = mix(h ^ f);
    }
    h |= 1;
    let mut i = (h >> 20) as usize % (STACKS - 1) + 1;
    for _ in 0..4096 {
        let s = stack(i);
        match s.hash.compare_exchange(0, h, AcqRel, Acquire) {
            Ok(_) => {
                for (a, b) in s.frames.iter().zip(&frames[..n]) {
                    a.store(*b, Relaxed);
                }
                s.name.store(name, Relaxed);
                s.depth.store(n as u32, Release);
                return i as u32;
            }
            Err(x) if x == h => return i as u32,
            Err(_) => i = i % (STACKS - 1) + 1,
        }
    }
    0
}
fn place(at: u64) -> (usize, usize) {
    let h = mix(at >> 3);
    (h as usize % SHARDS, (h >> 32) as usize % PER)
}
fn slot(shard: usize, i: usize) -> *mut Slot {
    unsafe { (TABLE.load(Relaxed) as *mut Slot).add(shard * PER + i) }
}
fn lock(s: usize) {
    while LOCKS[s].lock.compare_exchange_weak(false, true, Acquire, Relaxed).is_err() {
        std::hint::spin_loop();
    }
}
fn unlock(s: usize) {
    LOCKS[s].lock.store(false, Release);
}
#[inline(always)]
fn insert(p: *mut u8, size: usize) {
    if p.is_null() || !ON.load(Relaxed) {
        return;
    }
    let stack_id = trace();
    let (s, mut i) = place(p as u64);
    lock(s);
    if LOCKS[s].used.load(Relaxed) as usize > PER * 15 / 16 {
        unlock(s);
        LOST.fetch_add(size as i64, Relaxed);
        return;
    }
    LOCKS[s].used.fetch_add(1, Relaxed);
    unsafe {
        while (*slot(s, i)).at != 0 {
            i = (i + 1) % PER;
        }
        *slot(s, i) = Slot { at: p as u64, size: size as u32, stack: stack_id };
    }
    unlock(s);
    LIVE.fetch_add(size as i64, Relaxed);
    let k = stack(stack_id as usize);
    k.live.fetch_add(size as i64, Relaxed);
    k.count.fetch_add(1, Relaxed);
}
fn remove(p: *mut u8) {
    if p.is_null() || !ON.load(Relaxed) {
        return;
    }
    let (s, mut i) = place(p as u64);
    lock(s);
    let mut gone = None;
    unsafe {
        loop {
            let x = *slot(s, i);
            if x.at == 0 {
                break;
            }
            if x.at == p as u64 {
                gone = Some(x);
                let mut hole = i;
                let mut j = i;
                loop {
                    j = (j + 1) % PER;
                    let y = *slot(s, j);
                    if y.at == 0 {
                        break;
                    }
                    let home = place(y.at).1;
                    if (j + PER - home) % PER >= (j + PER - hole) % PER {
                        *slot(s, hole) = y;
                        hole = j;
                    }
                }
                *slot(s, hole) = Slot { at: 0, size: 0, stack: 0 };
                LOCKS[s].used.fetch_sub(1, Relaxed);
                break;
            }
            i = (i + 1) % PER;
        }
    }
    unlock(s);
    if let Some(x) = gone {
        LIVE.fetch_sub(x.size as i64, Relaxed);
        let k = stack(x.stack as usize);
        k.live.fetch_sub(x.size as i64, Relaxed);
        k.count.fetch_sub(1, Relaxed);
    }
}

pub struct Tracked;
unsafe impl GlobalAlloc for Tracked {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { Jemalloc.alloc(l) };
        insert(p, l.size());
        p
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        let p = unsafe { Jemalloc.alloc_zeroed(l) };
        insert(p, l.size());
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        remove(p);
        unsafe { Jemalloc.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        remove(p);
        let q = unsafe { Jemalloc.realloc(p, l, size) };
        if q.is_null() { insert(p, l.size()) } else { insert(q, size) }
        q
    }
}

// SQLite's own memory goes the same way, only while tracking. The shipped binary gives it musl's malloc.
unsafe extern "C" fn x_malloc(n: c_int) -> *mut c_void {
    let p = unsafe { tikv_jemalloc_sys::malloc(n as usize) };
    insert(p.cast(), n as usize);
    p
}
unsafe extern "C" fn x_free(p: *mut c_void) {
    remove(p.cast());
    unsafe { tikv_jemalloc_sys::free(p) }
}
unsafe extern "C" fn x_realloc(p: *mut c_void, n: c_int) -> *mut c_void {
    remove(p.cast());
    let q = unsafe { tikv_jemalloc_sys::realloc(p, n as usize) };
    insert(q.cast(), n as usize);
    q
}
unsafe extern "C" fn x_size(p: *mut c_void) -> c_int {
    if p.is_null() { 0 } else { unsafe { tikv_jemalloc_sys::malloc_usable_size(p) as c_int } }
}
unsafe extern "C" fn x_round(n: c_int) -> c_int {
    (n + 7) & !7
}
unsafe extern "C" fn x_init(_: *mut c_void) -> c_int {
    0
}
unsafe extern "C" fn x_down(_: *mut c_void) {}

fn say(line: &str) {
    use std::io::Write as _;
    if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(format!("{DIR}/said")) {
        let _ = writeln!(f, "{line}");
    }
}

/// Before anything opens a database.
pub fn start() {
    if !std::path::Path::new(DIR).exists() {
        return;
    }
    let track = std::path::Path::new(DIR).join("track").exists();
    if track {
        unsafe {
            TABLE.store(map(SLOTS * size_of::<Slot>()), Relaxed);
            STACK.store(map(STACKS * size_of::<Stack>()), Relaxed);
            let m = sq::sqlite3_mem_methods {
                xMalloc: Some(x_malloc), xFree: Some(x_free), xRealloc: Some(x_realloc), xSize: Some(x_size),
                xRoundup: Some(x_round), xInit: Some(x_init), xShutdown: Some(x_down), pAppData: null_mut(),
            };
            let rc = sq::sqlite3_config(sq::SQLITE_CONFIG_MALLOC as c_int, &m as *const _);
            say(&format!("pid {} tracks, sqlite3_config {rc}", std::process::id()));
        }
        ON.store(true, SeqCst);
    } else {
        say(&format!("pid {} counts only", std::process::id()));
    }
    let _ = std::thread::Builder::new().name("probe".into()).spawn(move || {
        let mut top = 0;
        loop {
            std::thread::sleep(std::time::Duration::from_millis(50));
            let live = LIVE.load(Relaxed);
            if track && live > top + top / 40 + (1 << 20) {
                top = live;
                for i in 0..STACKS {
                    let s = stack(i);
                    if s.hash.load(Relaxed) != 0 {
                        s.peak.store(s.live.load(Relaxed), Relaxed);
                    }
                }
            }
            let ask = format!("{DIR}/ask");
            let Ok(label) = std::fs::read_to_string(&ask) else { continue };
            let _ = std::fs::remove_file(&ask);
            if label.trim() == "again" {
                top = 0;
                continue;
            }
            dump(label.trim(), track, top);
        }
    });
}

fn numbers(live_top: i64) -> String {
    let _ = ctl::epoch::advance();
    let r = |x: Result<usize, ctl::Error>| x.unwrap_or(0);
    let (mut now, mut high) = (0i64, 0i64);
    unsafe { sq::sqlite3_status64(sq::SQLITE_STATUS_MEMORY_USED as c_int, &mut now, &mut high, 0) };
    format!(
        "{{\"allocated\":{},\"active\":{},\"metadata\":{},\"resident\":{},\"mapped\":{},\"retained\":{},\"sqlite\":{now},\"sqliteHigh\":{high},\"tracked\":{},\"trackedTop\":{live_top},\"lost\":{}}}",
        r(ctl::stats::allocated::read()), r(ctl::stats::active::read()), r(ctl::stats::metadata::read()),
        r(ctl::stats::resident::read()), r(ctl::stats::mapped::read()), r(ctl::stats::retained::read()),
        LIVE.load(Relaxed), LOST.load(Relaxed)
    )
}

fn name(i: usize) -> String {
    let b: Vec<u8> = NAMES[i].iter().flat_map(|x| x.load(Relaxed).to_le_bytes()).take_while(|b| *b != 0).collect();
    String::from_utf8_lossy(&b).into_owned()
}

fn dump(label: &str, track: bool, top: i64) {
    let _ = std::fs::write(format!("{DIR}/{label}.json"), numbers(top));
    if track {
        // Which tree a thread belongs to: `engine-<id>`, `code-<id>`, `lint-<id>`.
        let mut trees: Vec<String> = Vec::new();
        let mut of = vec![31u8; 4096];
        for i in 1..4096 {
            let n = name(i);
            let Some((kind, id)) = n.split_once('-') else { continue };
            if !(kind == "engine" || kind.contains("code") || kind.contains("lint")) {
                continue;
            }
            let id: String = id.chars().take(3).collect();
            let at = trees.iter().position(|x| *x == id).unwrap_or_else(|| { trees.push(id); trees.len() - 1 });
            of[i] = at.min(30) as u8;
        }
        // Of each stack, written by the child: [leaf cross, leaf within, deep cross, deep within] asked for,
        // then the bytes on pages that are really there: [all, deep cross, deep within].
        let out = unsafe {
            libc::mmap(null_mut(), STACKS * 64, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED | libc::MAP_ANONYMOUS, -1, 0)
        } as *mut u64;
        for s in 0..SHARDS {
            lock(s);
        }
        let pid = unsafe { libc::fork() };
        if pid == 0 {
            ON.store(false, SeqCst);
            unsafe { compare(out, &of) };
            unsafe { libc::_exit(0) };
        }
        for s in 0..SHARDS {
            unlock(s);
        }
        let mut text = String::new();
        let rows: Vec<_> = (0..STACKS)
            .filter(|i| stack(*i).hash.load(Relaxed) != 0)
            .map(|i| (i, stack(i).live.load(Relaxed), stack(i).count.load(Relaxed), stack(i).peak.load(Relaxed)))
            .collect();
        let mut status = 0;
        unsafe { libc::waitpid(pid, &mut status, 0) };
        for (i, live, count, peak) in rows {
            if live == 0 && peak < 4096 {
                continue;
            }
            let s = stack(i);
            let d = |k: usize| unsafe { *out.add(i * 8 + k) };
            let _ = write!(text, "{}\t{live}\t{count}\t{peak}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t", name(s.name.load(Relaxed) as usize), d(0), d(1), d(2), d(3), d(4), d(5), d(6));
            for f in &s.frames[..s.depth.load(Acquire) as usize] {
                let _ = write!(text, "{:x} ", f.load(Relaxed));
            }
            text.push('\n');
        }
        let _ = std::fs::write(format!("{DIR}/{label}.stacks"), text);
        unsafe { libc::munmap(out.cast(), STACKS * 64) };
        say(&format!("{label}: compared, status {status}, {} trees", trees.len()));
        let maps = std::fs::read_to_string("/proc/self/maps").unwrap_or_default();
        let _ = std::fs::write(format!("{DIR}/maps"), maps);
    }
    let _ = std::fs::write(format!("{DIR}/{label}.done"), "");
}

fn find(at: u64) -> Option<usize> {
    let (s, mut i) = place(at);
    loop {
        let x = unsafe { *slot(s, i) };
        if x.at == at {
            return Some(s * PER + i);
        }
        if x.at == 0 {
            return None;
        }
        i = (i + 1) % PER;
    }
}

/// In a fork: no allocation. Round 0 compares only allocations without pointers to others (`leaf`). Then each
/// pointer counts as the content it leads to, eight steps deep (`deep`). A hash map's order is random for each
/// map, and spare capacity holds old bytes, so what is found the same is a lower bound.
unsafe fn compare(out: *mut u64, of: &[u8]) {
    unsafe {
        let table = TABLE.load(Relaxed) as *const Slot;
        let (mut low, mut high) = (u64::MAX, 0);
        for i in 0..SLOTS {
            let x = *table.add(i);
            if x.at != 0 {
                low = low.min(x.at);
                high = high.max(x.at + x.size as u64);
            }
        }
        // Before anything reads a page here: a read of one that is not there makes it look present.
        let there = map(SLOTS * 4) as *mut u32;
        let pages = libc::open(c"/proc/self/pagemap".as_ptr(), libc::O_RDONLY);
        let mut bits = [0u64; 512];
        for i in 0..SLOTS {
            let x = *table.add(i);
            if x.at == 0 {
                continue;
            }
            let (end, mut at) = (x.at + x.size as u64, x.at);
            let mut real = 0u64;
            if pages < 0 || x.size < 4096 {
                real = x.size as u64;
                at = end;
            }
            while at < end {
                let first = at >> 12;
                let n = (((end + 4095) >> 12) - first).min(512);
                let got = libc::pread(pages, bits.as_mut_ptr().cast(), n as usize * 8, (first * 8) as i64);
                if got != n as isize * 8 {
                    bits = [1 << 63; 512];
                }
                for (k, b) in bits[..n as usize].iter().enumerate() {
                    let (a, z) = (((first + k as u64) << 12).max(x.at), ((first + k as u64 + 1) << 12).min(end));
                    if b >> 62 != 0 {
                        real += z - a;
                    }
                }
                at = (first + n) << 12;
            }
            *there.add(i) = real as u32;
            *out.add(x.stack as usize * 8 + 4) += real;
        }
        let mut now = map(SLOTS * 8) as *mut u64;
        let mut next = map(SLOTS * 8) as *mut u64;
        let leaf = map(SLOTS) as *mut u8;
        for round in 0..9 {
            for i in 0..SLOTS {
                let x = *table.add(i);
                if x.at == 0 || (round > 0 && *leaf.add(i) == 1) {
                    if x.at != 0 {
                        *next.add(i) = *now.add(i);
                    }
                    continue;
                }
                let size = x.size as usize;
                let mut h = mix(size as u64 + 77);
                let mut points = false;
                for k in 0..size / 8 {
                    let mut w = *((x.at as *const u64).add(k));
                    // The two counters at the start of an `Arc` differ with who else holds it.
                    if k < 2 && size > 16 && w < 1 << 20 {
                        w = 0;
                    }
                    if w >= low && w < high {
                        points = true;
                        w = if round == 0 { 3 } else { find(w).map_or(5, |j| *now.add(j)) };
                    }
                    h = mix(h ^ w).wrapping_add(w);
                }
                for k in size / 8 * 8..size {
                    h = mix(h ^ *((x.at as *const u8).add(k)) as u64);
                }
                *leaf.add(i) = u8::from(!points);
                *next.add(i) = h;
            }
            std::mem::swap(&mut now, &mut next);
            if round == 0 {
                count(table, now, Some(leaf), out, 0, of, there);
            }
        }
        count(table, now, None, out, 2, of, there);
    }
}
unsafe fn count(table: *const Slot, hash: *const u64, leaf: Option<*mut u8>, out: *mut u64, k: usize, of: &[u8], there: *const u32) {
    unsafe {
        let seen = map(SLOTS * 16) as *mut (u64, u64);
        for i in 0..SLOTS {
            let x = *table.add(i);
            if x.at == 0 || leaf.is_some_and(|l| *l.add(i) == 0) {
                continue;
            }
            let h = *hash.add(i) | 1;
            let bit = 1u64 << of[stack(x.stack as usize).name.load(Relaxed) as usize];
            let mut j = mix(h) as usize % SLOTS;
            loop {
                let (a, mask) = *seen.add(j);
                if a == 0 {
                    *seen.add(j) = (h, bit);
                } else if a != h {
                    j = (j + 1) % SLOTS;
                    continue;
                } else {
                    let at = out.add(x.stack as usize * 8 + k + usize::from(mask & bit != 0));
                    *at += x.size as u64;
                    if k == 2 {
                        *at.add(3) += *there.add(i) as u64;
                    }
                    (*seen.add(j)).1 |= bit;
                }
                break;
            }
        }
        libc::munmap(seen.cast(), SLOTS * 16);
    }
}
