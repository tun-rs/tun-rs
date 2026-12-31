//! Checks that GRO doesn't heap-allocate once its table is warm. This is its
//! own test binary because it installs a counting global allocator.
#![cfg(all(target_os = "linux", not(target_env = "ohos")))]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use tun_rs::{checksum, checksum_no_fold, GROTable, VirtioNetHdr, VIRTIO_NET_HDR_LEN};

struct CountingAlloc;

thread_local! {
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

fn record_allocation() {
    let _ = ALLOCATIONS.try_with(|count| count.set(count.get() + 1));
}

// SAFETY: Every method forwards to `System` with the caller's arguments.
unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        record_allocation();
        // SAFETY: The caller upholds `GlobalAlloc::alloc`'s contract.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        record_allocation();
        // SAFETY: The caller upholds `GlobalAlloc::alloc_zeroed`'s contract.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        record_allocation();
        // SAFETY: The caller upholds `GlobalAlloc::realloc`'s contract.
        unsafe { System.realloc(ptr, layout, new_size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: The caller upholds `GlobalAlloc::dealloc`'s contract.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

const TCP: u8 = 6;
const UDP: u8 = 17;
const PAYLOAD_LEN: usize = 1000;
const BUF_CAPACITY: usize = 2 * VIRTIO_NET_HDR_LEN + u16::MAX as usize;

/// Builds a virtio header followed by an IPv4 or IPv6 TCP or UDP packet.
fn make_buf(is_v6: bool, proto: u8, seq: u32, ack: u32) -> Vec<u8> {
    let iph_len = if is_v6 { 40 } else { 20 };
    let l4_len = if proto == TCP { 20 } else { 8 };
    let transport_len = (l4_len + PAYLOAD_LEN) as u16;
    let mut pkt = vec![0u8; iph_len + l4_len + PAYLOAD_LEN];
    let (src, dst) = if is_v6 {
        pkt[0] = 0x60;
        pkt[4..6].copy_from_slice(&transport_len.to_be_bytes());
        pkt[6] = proto;
        pkt[7] = 64;
        pkt[8..24].copy_from_slice(&[0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]);
        pkt[24..40].copy_from_slice(&[0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2]);
        (8..24, 24..40)
    } else {
        let total_len = pkt.len() as u16;
        pkt[0] = 0x45;
        pkt[2..4].copy_from_slice(&total_len.to_be_bytes());
        pkt[6] = 0x40;
        pkt[8] = 64;
        pkt[9] = proto;
        pkt[12..16].copy_from_slice(&[10, 0, 0, 1]);
        pkt[16..20].copy_from_slice(&[10, 0, 0, 2]);
        let ip_checksum = !checksum(&pkt[..iph_len], 0);
        pkt[10..12].copy_from_slice(&ip_checksum.to_be_bytes());
        (12..16, 16..20)
    };

    let l4 = &mut pkt[iph_len..];
    l4[0..2].copy_from_slice(&10000u16.to_be_bytes());
    l4[2..4].copy_from_slice(&10001u16.to_be_bytes());
    let checksum_at = if proto == TCP {
        l4[4..8].copy_from_slice(&seq.to_be_bytes());
        l4[8..12].copy_from_slice(&ack.to_be_bytes());
        l4[12] = 5 << 4;
        l4[13] = 0x10; // ACK
        l4[14..16].copy_from_slice(&4096u16.to_be_bytes());
        16
    } else {
        l4[4..6].copy_from_slice(&transport_len.to_be_bytes());
        6
    };
    l4[l4_len..].fill(seq as u8);

    let [len_hi, len_lo] = transport_len.to_be_bytes();
    let pseudo = checksum_no_fold(&pkt[src], 0);
    let pseudo = checksum_no_fold(&pkt[dst], pseudo);
    let pseudo = checksum_no_fold(&[0, proto, len_hi, len_lo], pseudo);
    let l4_checksum = !checksum(&pkt[iph_len..], pseudo);
    pkt[iph_len + checksum_at..][..2].copy_from_slice(&l4_checksum.to_be_bytes());

    let mut buf = vec![0u8; VIRTIO_NET_HDR_LEN];
    buf.extend_from_slice(&pkt);
    buf
}

/// Six flows of eight packets each: TCP appends, TCP prepends (segments in
/// reverse order, on a different ACK) and UDP, over IPv4 and IPv6.
fn templates() -> Vec<Vec<u8>> {
    let seq = |i: u32| 1 + i * PAYLOAD_LEN as u32;
    let mut templates = Vec::new();
    for is_v6 in [false, true] {
        templates.extend((0..8).map(|i| make_buf(is_v6, TCP, seq(i), 1)));
        templates.extend((0..8).rev().map(|i| make_buf(is_v6, TCP, seq(i), 2)));
        templates.extend((0..8).map(|i| make_buf(is_v6, UDP, i, 0)));
    }
    templates
}

fn refill(bufs: &mut [Vec<u8>], templates: &[Vec<u8>]) {
    for (buf, template) in bufs.iter_mut().zip(templates) {
        buf.clear();
        buf.extend_from_slice(template);
    }
}

#[test]
fn warm_gro_does_not_allocate() {
    let templates = templates();
    let mut bufs: Vec<Vec<u8>> = templates
        .iter()
        .map(|_| Vec::with_capacity(BUF_CAPACITY))
        .collect();
    let mut table = GROTable::new();

    // The first pass warms the table.
    refill(&mut bufs, &templates);
    table
        .apply_gro(&mut bufs, VIRTIO_NET_HDR_LEN, true)
        .unwrap();

    refill(&mut bufs, &templates);
    let before = ALLOCATIONS.with(Cell::get);
    table
        .apply_gro(&mut bufs, VIRTIO_NET_HDR_LEN, true)
        .unwrap();
    let allocated = ALLOCATIONS.with(Cell::get) - before;

    let coalesced = bufs
        .iter()
        .filter(|buf| VirtioNetHdr::decode(buf).unwrap().gso_size != 0)
        .count();
    assert_eq!(coalesced, 6, "each flow should coalesce into one packet");
    assert_eq!(allocated, 0, "warm apply_gro allocated {allocated} times");
}
