//! Integration test: encode a 1 MiB object, drop 2 shards, reconstruct.

use vaults3_erasure::ReedSolomon;

#[test]
fn roundtrip_1mib_drop_2() {
    let rs   = ReedSolomon::new(4, 2);
    let data: Vec<u8> = (0u8..=255).cycle().take(1024 * 1024).collect();
    let shards = rs.encode(&data).unwrap();
    assert_eq!(shards.len(), 6);

    // Drop shards 1 and 4
    let present: Vec<Option<Vec<u8>>> = shards.iter().enumerate()
        .map(|(i, s)| if i == 1 || i == 4 { None } else { Some(s.clone()) })
        .collect();

    let recovered = rs.reconstruct(present).unwrap();
    let joined    = rs.join(&recovered, data.len());
    assert_eq!(joined, data, "reconstructed data must match original");
}

#[test]
fn all_configs_roundtrip() {
    for (d, p) in [(4,2),(6,3),(8,4),(10,4)] {
        let rs   = ReedSolomon::new(d, p);
        let data: Vec<u8> = (0u8..=255).cycle().take(64 * 1024).collect();
        let shards = rs.encode(&data).unwrap();
        // Drop exactly `p` shards
        let present: Vec<Option<Vec<u8>>> = shards.iter().enumerate()
            .map(|(i,s)| if i < p { None } else { Some(s.clone()) })
            .collect();
        let rec = rs.reconstruct(present).unwrap();
        assert_eq!(rs.join(&rec, data.len()), data, "RS({d},{p}) failed");
    }
}
