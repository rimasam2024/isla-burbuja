//! Módulo `Comidas`: modelo de datos y tarjetas (lógica pura, sin red).
//!
//! Los datos vienen del esquema de la PWA de Comidas (Supabase). Aquí solo se
//! interpretan y se convierten en tarjetas de proveedor para la isla.

use std::collections::HashMap;

use serde::Deserialize;

use crate::protocol::{Card, CardAction, Priority};

/// Proveedor de las tarjetas.
pub const PROVIDER: &str = "comidas";
pub const CARD_TODAY: &str = "comidas.hoy";
pub const CARD_THAW: &str = "comidas.descongelar";
pub const CARD_SHOP: &str = "comidas.compra";
pub const CARD_LEFTOVERS: &str = "comidas.sobras";
/// Todos los ids de tarjeta que puede emitir el módulo.
pub const CARD_IDS: [&str; 4] = [CARD_TODAY, CARD_THAW, CARD_SHOP, CARD_LEFTOVERS];

/// Prefijo de las acciones «marcar como hecho» (`cooked:comida`, `cooked:cena`).
pub const ACTION_COOKED_PREFIX: &str = "cooked:";
/// Acción «abrir la PWA en la vista de esta tarjeta».
pub const ACTION_OPEN: &str = "open";

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct ShopSummary {
    #[serde(default)]
    pub count: u32,
    #[serde(default)]
    pub names: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Household {
    pub id: String,
    #[serde(default)]
    pub name: String,
    /// Día de la compra (0 = domingo … 6 = sábado).
    #[serde(default)]
    pub shop_day: Option<u8>,
    #[serde(default)]
    pub shop_summary: ShopSummary,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct PlanBody {
    /// Un vector por día con los nombres de plato (`""` = sin plato). Las filas
    /// antiguas llevan tres huecos (desayuno, comida, cena).
    #[serde(default)]
    pub days: Vec<Vec<String>>,
    /// Descongelados por índice de día.
    #[serde(default)]
    pub thaw: HashMap<String, Vec<String>>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct PlanRow {
    pub id: String,
    #[serde(default)]
    pub kind: String,
    /// `AAAA-MM-DD`.
    pub start_date: String,
    #[serde(default)]
    pub plan: PlanBody,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Leftover {
    pub id: String,
    pub recipe: String,
    #[serde(default)]
    pub place: String,
    /// `AAAA-MM-DD`.
    pub expires_on: String,
}

/// Todo lo que necesita el módulo para generar tarjetas.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ComidasData {
    pub household: Household,
    /// Planes de la casa (semana y mes), del más reciente al más antiguo.
    pub plans: Vec<PlanRow>,
    pub leftovers: Vec<Leftover>,
}

/// Convierte `AAAA-MM-DD` en días desde 1970-01-01.
pub fn parse_date(s: &str) -> Option<i64> {
    let mut it = s.get(..10)?.split('-');
    let y: i64 = it.next()?.parse().ok()?;
    let m: i64 = it.next()?.parse().ok()?;
    let d: i64 = it.next()?.parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // Algoritmo de H. Hinnant (days_from_civil).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// Día de la semana de un día-epoch (0 = domingo).
pub fn weekday(epoch_day: i64) -> u8 {
    (epoch_day + 4).rem_euclid(7) as u8
}

impl PlanRow {
    /// Platos `[comida, cena]` del día `epoch_day`, si el plan lo cubre.
    pub fn meals_on(&self, epoch_day: i64) -> Option<[String; 2]> {
        let idx = epoch_day - parse_date(&self.start_date)?;
        let row = self.plan.days.get(usize::try_from(idx).ok()?)?;
        let row = if row.len() == 3 { &row[1..] } else { &row[..] };
        let get = |i: usize| row.get(i).cloned().unwrap_or_default();
        Some([get(0), get(1)])
    }

    /// Descongelados que hay que sacar hoy para el día `epoch_day`.
    pub fn thaw_for(&self, epoch_day: i64) -> Vec<String> {
        let Some(start) = parse_date(&self.start_date) else {
            return Vec::new();
        };
        self.plan
            .thaw
            .get(&(epoch_day - start).to_string())
            .cloned()
            .unwrap_or_default()
    }
}

fn action(id: &str, label: &str) -> CardAction {
    CardAction {
        id: id.into(),
        label: label.into(),
        icon: None,
    }
}

fn card(id: &str, priority: Priority, title: String, subtitle: Option<String>) -> Card {
    Card {
        id: id.into(),
        provider: PROVIDER.into(),
        priority,
        title,
        subtitle,
        icon: None,
        progress: None,
        actions: vec![action(ACTION_OPEN, "Abrir")],
        expires_at_ms: None,
    }
}

/// Genera las tarjetas que tocan hoy (`today` en días desde 1970-01-01, hora
/// local). Las tarjetas que no aplican simplemente no aparecen.
pub fn build_cards(data: &ComidasData, today: i64) -> Vec<Card> {
    let mut out = Vec::new();

    {
        let plan = data.plans.iter().find(|p| p.meals_on(today).is_some());
        if let Some(meals) = plan.and_then(|p| p.meals_on(today)) {
            let [lunch, dinner] = &meals;
            let mut parts = Vec::new();
            let mut actions = Vec::new();
            if !lunch.is_empty() {
                parts.push(format!("Comida: {lunch}"));
                actions.push(action(
                    &format!("{ACTION_COOKED_PREFIX}comida"),
                    "Comida hecha",
                ));
            }
            if !dinner.is_empty() {
                parts.push(format!("Cena: {dinner}"));
                actions.push(action(&format!("{ACTION_COOKED_PREFIX}cena"), "Cena hecha"));
            }
            if !parts.is_empty() {
                let mut c = card(
                    CARD_TODAY,
                    Priority::Normal,
                    "Hoy comes…".into(),
                    Some(parts.join(" · ")),
                );
                actions.push(action(ACTION_OPEN, "Abrir"));
                c.actions = actions;
                out.push(c);
            }
        }
        let thaw = data
            .plans
            .iter()
            .map(|p| p.thaw_for(today + 1))
            .find(|t| !t.is_empty())
            .unwrap_or_default();
        if !thaw.is_empty() {
            out.push(card(
                CARD_THAW,
                Priority::Normal,
                "Saca del congelador".into(),
                Some(thaw.join(" · ")),
            ));
        }
    }

    let shop = &data.household.shop_summary;
    if shop.count > 0 && data.household.shop_day == Some(weekday(today)) {
        let list = shop.names.join(", ");
        out.push(card(
            CARD_SHOP,
            Priority::Normal,
            format!("Hoy toca compra ({} productos)", shop.count),
            (!list.is_empty()).then_some(list),
        ));
    }

    let mut expiring: Vec<(&Leftover, i64)> = data
        .leftovers
        .iter()
        .filter_map(|l| parse_date(&l.expires_on).map(|d| (l, d - today)))
        .filter(|(_, left)| *left <= 1)
        .collect();
    expiring.sort_by_key(|(_, left)| *left);
    if !expiring.is_empty() {
        let names: Vec<String> = expiring
            .iter()
            .map(|(l, left)| match left {
                i64::MIN..=-1 => format!("{} (caducadas)", l.recipe),
                0 => format!("{} (hoy)", l.recipe),
                _ => format!("{} (mañana)", l.recipe),
            })
            .collect();
        out.push(card(
            CARD_LEFTOVERS,
            Priority::Normal,
            "Sobras por consumir".into(),
            Some(names.join(" · ")),
        ));
    }
    out
}
