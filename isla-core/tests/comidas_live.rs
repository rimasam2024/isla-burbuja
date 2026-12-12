//! Prueba contra un Supabase real. Solo con `ISLA_COMIDAS_URL` e `ISLA_COMIDAS_KEY`:
//! `cargo test -p isla-core --test comidas_live -- --ignored`
use isla_core::comidas_net::*;
use std::sync::{Arc, Mutex};

fn env() -> (String, String) {
    (
        std::env::var("ISLA_COMIDAS_URL").expect("ISLA_COMIDAS_URL"),
        std::env::var("ISLA_COMIDAS_KEY").expect("ISLA_COMIDAS_KEY"),
    )
}

#[test]
#[ignore]
fn auth_rechaza_credenciales_malas() {
    let (u, k) = env();
    let mut c = Client::new(&u, &k).unwrap();
    let e = c
        .sign_in_password("nadie@example.invalid", "x")
        .unwrap_err();
    assert!(matches!(e, ComidasError::Auth(_)), "{e:?}");
}

#[test]
#[ignore]
fn realtime_conecta_y_se_detiene() {
    let (u, k) = env();
    let t = Arc::new(Mutex::new(k.clone()));
    let h = spawn_realtime(
        u,
        k,
        "00000000-0000-0000-0000-000000000000".into(),
        t,
        || {},
    );
    std::thread::sleep(std::time::Duration::from_secs(4));
    drop(h);
}

#[test]
#[ignore]
fn descubre_config_de_la_pwa() {
    let app = std::env::var("ISLA_COMIDAS_APP").expect("ISLA_COMIDAS_APP");
    let (u, k) = discover(&app).unwrap();
    assert!(u.starts_with("https://") && !k.is_empty());
}
