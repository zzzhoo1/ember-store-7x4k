use vaults3_tiering::{
    policy::{TierRule, TierTarget, TieringPolicy},
    engine::{ObjectMeta, TieringEngine},
};
use chrono::{Duration, Utc};

fn make_engine(days_access: u32) -> (TieringEngine, ObjectMeta) {
    let policy = TieringPolicy {
        bucket: "media".into(),
        rules: vec![
            TierRule {
                name: "warm-after-30d".into(),
                prefix: None,
                days_since_last_access: Some(30),
                days_since_creation: None,
                target_tier: TierTarget::Warm,
                enabled: true,
            },
            TierRule {
                name: "cold-after-90d".into(),
                prefix: None,
                days_since_last_access: Some(90),
                days_since_creation: None,
                target_tier: TierTarget::Cold,
                enabled: true,
            },
        ],
    };
    let engine = TieringEngine::new(vec![policy]);
    let obj = ObjectMeta {
        bucket: "media".into(),
        key: "video/clip.mp4".into(),
        size: 1024 * 1024,
        last_access: Utc::now() - Duration::days(days_access as i64),
        created_at: Utc::now() - Duration::days(days_access as i64),
        current_tier: TierTarget::Hot,
    };
    (Arc::new(engine), obj)
}

use std::sync::Arc;

#[test]
fn no_transition_under_30d() {
    let (e, obj) = make_engine(10);
    assert!(e.evaluate(&obj).is_none());
}

#[test]
fn transitions_to_warm_at_31d() {
    let (e, obj) = make_engine(31);
    assert_eq!(e.evaluate(&obj), Some(TierTarget::Warm));
}

#[test]
fn transitions_to_cold_at_91d() {
    let mut obj = make_engine(91).1;
    let engine  = make_engine(91).0;
    obj.current_tier = TierTarget::Warm;
    assert_eq!(engine.evaluate(&obj), Some(TierTarget::Cold));
}
