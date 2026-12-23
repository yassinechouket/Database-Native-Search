use catalog::{Filters, Request};
use serde_json::{Value, json};

fn request(body: Value) -> Request {
    serde_json::from_value(body).unwrap()
}

#[track_caller]
fn assert_rejected(body: Value, reason: &str) {
    let error = request(body).parse().unwrap_err().to_string();
    assert!(error.contains(reason), "got {error:?}, want {reason:?}");
}

#[test]
fn only_the_query_is_required() {
    let request = request(json!({"query": "pump"}));

    assert_eq!(request.limit, 20);
    assert_eq!(request.filters, Filters::default());
    assert!(request.parse().is_ok());
}

#[test]
fn reads_every_filter() {
    let request = request(json!({
        "query": "pump",
        "filters": {
            "available": true,
            "category": ["pump", "valve"],
            "price_cents": {"gte": 1000, "lt": 50_000}
        },
        "limit": 3
    }));

    let price = request.filters.price_cents.as_ref().unwrap();
    assert_eq!((price.gte, price.lt), (1000, 50_000));
    assert_eq!(request.filters.available, Some(true));
    assert_eq!(
        request.filters.category.as_ref().unwrap(),
        &["pump", "valve"]
    );
    assert_eq!(request.limit, 3);
    assert!(request.parse().is_ok());
}

#[test]
fn rejects_unknown_fields_including_a_tenant() {
    for body in [
        json!({"query": "pump", "tenant_id": 1}),
        json!({"query": "pump", "filters": {"tenant_id": 1}}),
        json!({"query": "pump", "filters": {"price_cents": {"gte": 1, "lt": 2, "lte": 3}}}),
    ] {
        assert!(
            serde_json::from_value::<Request>(body.clone()).is_err(),
            "{body}"
        );
    }
}

#[test]
fn limit_is_1_to_100() {
    for limit in [1, 100] {
        assert!(
            request(json!({"query": "pump", "limit": limit}))
                .parse()
                .is_ok()
        );
    }
    for limit in [0, 101] {
        assert_rejected(json!({"query": "pump", "limit": limit}), "limit");
    }
}

#[test]
fn price_range_must_contain_a_price() {
    let body =
        |gte, lt| json!({"query": "pump", "filters": {"price_cents": {"gte": gte, "lt": lt}}});

    assert!(request(body(10, 11)).parse().is_ok());
    assert_rejected(body(10, 10), "price range");
    assert_rejected(body(11, 10), "price range");
}

#[test]
fn category_filter_takes_1_to_100_values() {
    let body = |count| json!({"query": "pump", "filters": {"category": vec!["pump"; count]}});

    for count in [1, 100] {
        assert!(request(body(count)).parse().is_ok());
    }
    for count in [0, 101] {
        assert_rejected(body(count), "category");
    }
}
