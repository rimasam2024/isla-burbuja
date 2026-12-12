use isla_core::*;

#[test]
fn json_vacio_da_los_valores_por_defecto() {
    let config = config_from_json("{}".into()).unwrap();
    assert_eq!(config.schema, CONFIG_SCHEMA);
    assert_eq!(config, IslandConfig::default());
    assert_eq!(config.behavior, BehaviorConfig::default());
    assert_eq!(config.theme, ThemeConfig::default());
}

#[test]
fn json_sin_schema_se_migra_a_la_actual() {
    let config = config_from_json(r#"{"theme":{"mode":"dark"}}"#.into()).unwrap();
    assert_eq!(config.schema, CONFIG_SCHEMA);
    assert_eq!(config.theme.mode, ThemeMode::Dark);
}

#[test]
fn schema_futuro_da_error_de_version() {
    assert!(matches!(
        config_from_json(r#"{"schema":99}"#.into()),
        Err(CoreError::UnsupportedVersion {
            found: 99,
            expected: CONFIG_SCHEMA
        })
    ));
}

#[test]
fn contraste_fuera_de_rango_da_out_of_range() {
    assert!(matches!(
        config_from_json(r#"{"theme":{"contrast":2.0}}"#.into()),
        Err(CoreError::OutOfRange { .. })
    ));
}

#[test]
fn ida_y_vuelta_de_json_es_identica() {
    let mut config = IslandConfig::default();
    config.theme.mode = ThemeMode::Dark;
    config.theme.variant = SchemeVariant::Expressive;
    config.behavior.settle_ms = 1_234;
    let json = config_to_json(config.clone()).unwrap();
    let back = config_from_json(json).unwrap();
    assert_eq!(back, config);
}

#[test]
fn campos_desconocidos_o_ausentes_no_rompen() {
    let with_unknown = config_from_json(r#"{"schema":1,"desconocido":42}"#.into()).unwrap();
    assert_eq!(with_unknown, IslandConfig::default());

    let partial = config_from_json(r#"{"behavior":{"notification_ms":1500}}"#.into()).unwrap();
    assert_eq!(partial.behavior.notification_ms, 1_500);
    assert_eq!(
        partial.behavior.system_ms,
        BehaviorConfig::default().system_ms
    );
}
