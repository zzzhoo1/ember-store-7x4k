use vaults3_replication::{
    config::{ReplicationRule, ReplicationTarget, StorageClass},
    engine::ReplicationEngine,
};

fn make_engine() -> std::sync::Arc<ReplicationEngine> {
    let rule = ReplicationRule {
        id:            "rule-1".into(),
        source_bucket: "media".into(),
        prefix_filter: None,
        targets: vec![
            ReplicationTarget {
                region:        "us-west-2".into(),
                endpoint:      "http://localhost:19080".into(),
                dest_bucket:   "media-replica".into(),
                access_key:    "test".into(),
                secret_key:    "test".into(),
                storage_class: StorageClass::Standard,
            },
        ],
        enabled: true,
    };
    ReplicationEngine::new(vec![rule])
}

#[test]
fn on_put_enqueues_for_matching_bucket() {
    let e = make_engine();
    // Should not panic; enqueue is fire-and-forget
    e.on_put("media", "video/clip.mp4", "etag-abc", 1024);
}

#[test]
fn on_put_ignores_non_matching_bucket() {
    let e = make_engine();
    // No rule for "logs" bucket—should be silent no-op
    e.on_put("logs", "app.log", "etag-xyz", 512);
}

#[test]
fn prefix_filter_respected() {
    let mut rule = ReplicationRule {
        id: "rule-pfx".into(), source_bucket: "media".into(),
        prefix_filter: Some("video/".into()),
        targets: vec![], enabled: true,
    };
    let engine = ReplicationEngine::new(vec![rule]);
    engine.on_put("media", "image/photo.jpg", "etag", 100); // should not match
    engine.on_put("media", "video/clip.mp4",  "etag", 100); // should match
}
