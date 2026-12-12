use isla_core::comidas::*;

fn data(json_plan: &str) -> ComidasData {
    let plan: PlanRow = serde_json::from_str(json_plan).unwrap();
    ComidasData {
        household: serde_json::from_str(
            r#"{"id":"h","shop_day":6,"shop_summary":{"count":3,"names":["Leche","Pan","Huevos"]}}"#,
        )
        .unwrap(),
        plans: vec![plan],
        leftovers: serde_json::from_str(
            r#"[{"id":"1","recipe":"Lentejas","place":"nevera","expires_on":"2026-12-13"},
                {"id":"2","recipe":"Arroz","place":"nevera","expires_on":"2026-12-20"}]"#,
        )
        .unwrap(),
    }
}

const PLAN: &str = r#"{"id":"p","kind":"week","start_date":"2026-12-12",
  "plan":{"days":[["Pollo","Tortilla"],["x","Pasta","Sopa"]],"thaw":{"1":["Pollo para Curry (comida)"]}}}"#;

#[test]
fn dates() {
    assert_eq!(parse_date("1970-01-01"), Some(0));
    assert_eq!(parse_date("2026-12-12"), Some(20_799));
    assert_eq!(weekday(parse_date("2026-12-12").unwrap()), 6); // sábado
    assert_eq!(parse_date("basura"), None);
}

#[test]
fn cards_today_thaw_shop_leftovers() {
    let d = data(PLAN);
    let today = parse_date("2026-12-12").unwrap(); // sábado = día de compra
    let cards = build_cards(&d, today);
    let ids: Vec<_> = cards.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, [CARD_TODAY, CARD_THAW, CARD_SHOP, CARD_LEFTOVERS]);
    assert_eq!(
        cards[0].subtitle.as_deref(),
        Some("Comida: Pollo · Cena: Tortilla")
    );
    assert!(cards[0].actions.iter().any(|a| a.id == "cooked:cena"));
    assert_eq!(cards[3].subtitle.as_deref(), Some("Lentejas (mañana)"));
}

#[test]
fn legacy_three_slot_rows_and_out_of_range() {
    let d = data(PLAN);
    let next = parse_date("2026-12-13").unwrap();
    let cards = build_cards(&d, next);
    assert_eq!(
        cards[0].subtitle.as_deref(),
        Some("Comida: Pasta · Cena: Sopa")
    );
    // Fuera del plan: sin tarjeta de hoy.
    let far = parse_date("2027-03-01").unwrap();
    assert!(build_cards(&d, far).iter().all(|c| c.id != CARD_TODAY));
}

#[test]
fn nothing_to_show() {
    assert!(build_cards(&ComidasData::default(), 20_799).is_empty());
}

#[test]
fn parses_pwa_config_js() {
    use isla_core::comidas_net::parse_pwa_config;
    let js = "export const SUPABASE_URL='https://abc.supabase.co/';\nexport const SUPABASE_KEY=\"sb_publishable_x\";\nexport const VAPID_PUBLIC='y';";
    assert_eq!(
        parse_pwa_config(js),
        Some(("https://abc.supabase.co".into(), "sb_publishable_x".into()))
    );
    assert_eq!(parse_pwa_config("nada"), None);
    assert_eq!(
        parse_pwa_config("const SUPABASE_URL='http://x';const SUPABASE_KEY='k';"),
        None
    );
}
