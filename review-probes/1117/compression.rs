#[cfg(test)]
mod review_encoding {
    use super::*;
    use miniz_oxide::deflate::compress_to_vec;
    fn rss() -> usize {
        std::fs::read_to_string("/proc/self/status").unwrap().lines()
            .find_map(|s| s.strip_prefix("VmRSS:").map(|v| v.split_whitespace().next().unwrap().parse().unwrap())).unwrap()
    }
    #[test]
    fn review_compression_exact_and_bounded() {
        let raw = br#"[["t",["a"],["t"]],["a",[],[]]]"#;
        let packed = Packed { hash: "collision-is-not-proof".into(), bytes: compress_to_vec(raw, 3) };
        let mut accepted = 0;
        let mut refused = 0;
        for level in 0..=9 {
            let old = compress_to_vec(raw, level);
            assert!(same_walk(&old, &packed), "level {level}"); accepted += 1;
            for cut in 0..old.len() {
                assert!(!same_walk(&old[..cut], &packed), "level {level} cut {cut}"); refused += 1;
            }
            for suffix in [vec![0], vec![255; 32], old.clone()] {
                let mut trailing = old.clone(); trailing.extend(suffix);
                assert!(!same_walk(&trailing, &packed)); refused += 1;
            }
            let wrong = compress_to_vec(br#"[["t",["b"],["t"]],["a",[],[]]]"#, level);
            assert!(!same_walk(&wrong, &packed)); refused += 1;
        }
        for bad in [vec![], vec![255; 16], vec![0; 128]] {
            assert!(!same_walk(&bad, &packed)); refused += 1;
        }
        let bomb = compress_to_vec(&vec![b'a'; 64 * 1024 * 1024], 6);
        let before = rss();
        for _ in 0..50 { assert!(!same_walk(&bomb, &packed)); }
        let after = rss();
        assert!(after.saturating_sub(before) < 4096, "unbounded inflation: {before} -> {after}");
        println!("ROW compression accepted={accepted} refused={refused} bomb_raw=67108864 bomb_compressed={} calls=50 current_raw={} output_cap={} rss_before_kb={before} rss_after_kb={after}", bomb.len(), raw.len(), raw.len()+1);
    }
}
