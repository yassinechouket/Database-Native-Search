use catalog::Product;
use serde_json::{Value, json};

fn pump() -> Value {
    json!({
        "id": 2, "tenant_id": 0, "name": "industrial stainless steel pump 2 inch",
        "brand": "Atlas001", "category": "pump", "description": "",
        "sku": "PUMP-SS-002", "price_cents": 12_500, "available": true,
        "listed": "2020-01-01"
    })
}

#[test]
fn reads_a_catalog_row() {
    let product: Product = serde_json::from_value(pump()).unwrap();

    assert_eq!(
        product,
        Product {
            id: 2,
            tenant_id: 0,
            name: "industrial stainless steel pump 2 inch".into(),
            brand: "Atlas001".into(),
            category: "pump".into(),
            description: String::new(),
            sku: "PUMP-SS-002".into(),
            price_cents: 12_500,
            available: true,
            listed: "2020-01-01".into(),
        }
    );
}

#[test]
fn rejects_an_unknown_field() {
    let mut row = pump();
    row["colour"] = json!("red");

    assert!(serde_json::from_value::<Product>(row).is_err());
}

#[test]
fn rejects_a_missing_field() {
    let mut row = pump();
    row.as_object_mut().unwrap().remove("tenant_id");

    assert!(serde_json::from_value::<Product>(row).is_err());
}

#[test]
fn rejects_a_negative_price() {
    let mut row = pump();
    row["price_cents"] = json!(-1);

    assert!(serde_json::from_value::<Product>(row).is_err());
}
