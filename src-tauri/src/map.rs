// The territories of a player for the map page of the launcher
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Deserialize)]
struct Point {
    x: f64,
    z: f64,
}

#[derive(Deserialize)]
struct Claim {
    #[serde(default)]
    id: i64,
    #[serde(default)]
    name: String,
    #[serde(default)]
    nick: String,
    #[serde(default)]
    kind: String,
    #[serde(default, rename = "mapId")]
    map_id: String,
    #[serde(default)]
    points: Vec<Point>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct MyClaim {
    id: i64,
    name: String,
    kind: String,
    world: String,
    x: f64,
    z: f64,
}

/// The claims of one owner with the middle of each (the middle of its box: the corners of a border are uneven)
fn claims_of(claims: Vec<Claim>, nick: &str) -> Vec<MyClaim> {
    let mut mine: Vec<MyClaim> = claims
        .into_iter()
        .filter(|claim| claim.nick.eq_ignore_ascii_case(nick) && !claim.points.is_empty())
        .map(|claim| {
            let (mut min_x, mut max_x, mut min_z, mut max_z) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
            for point in &claim.points {
                min_x = min_x.min(point.x);
                max_x = max_x.max(point.x);
                min_z = min_z.min(point.z);
                max_z = max_z.max(point.z);
            }
            MyClaim {
                id: claim.id,
                name: claim.name,
                kind: claim.kind,
                world: if claim.map_id.is_empty() { "world".to_string() } else { claim.map_id },
                x: ((min_x + max_x) / 2.0).round(),
                z: ((min_z + max_z) / 2.0).round(),
            }
        })
        .collect();
    mine.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    mine
}

/// The approved territories of a player, from the public list of the site
#[tauri::command]
pub async fn get_my_claims(nick: String) -> Result<Vec<MyClaim>, String> {
    if nick.trim().is_empty() || nick.chars().count() > 32 || nick.chars().any(|c| c.is_control()) {
        return Err("Не удалось определить ник".to_string());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let res = crate::http::blocking()
            .get(format!("{}/claims", crate::config::API_BASE))
            .timeout(Duration::from_secs(15))
            .send()
            .map_err(|err| format!("Сайт не отвечает: {err}"))?;
        if !res.status().is_success() {
            return Err(format!("Сайт ответил ошибкой ({})", res.status()));
        }
        let claims: Vec<Claim> = res.json().map_err(|err| format!("Не удалось разобрать список территорий: {err}"))?;
        Ok(claims_of(claims, &nick))
    })
    .await
    .map_err(|err| err.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn claim(id: i64, name: &str, nick: &str, points: &[(f64, f64)]) -> Claim {
        Claim {
            id,
            name: name.to_string(),
            nick: nick.to_string(),
            kind: "territory".to_string(),
            map_id: "world".to_string(),
            points: points.iter().map(|&(x, z)| Point { x, z }).collect(),
        }
    }

    #[test]
    fn only_the_claims_of_the_owner_come_out_with_the_middle_of_the_box() {
        let list = vec![
            claim(1, "Дом", "Kot", &[(0.5, 0.5), (10.5, 0.5), (10.5, 20.5), (0.5, 20.5)]),
            claim(2, "Чужое", "Other", &[(1.0, 1.0)]),
            claim(3, "Арка", "kot", &[(-10.0, 4.0), (30.0, 8.0), (-10.0, 8.0)]),
            claim(4, "Пустое", "Kot", &[]),
        ];
        let mine = claims_of(list, "KOT");
        assert_eq!(mine.len(), 2, "the owner is found without regard to the case, an empty border is left out");
        assert_eq!(mine[0].name, "Арка");
        assert_eq!((mine[0].x, mine[0].z), (10.0, 6.0));
        assert_eq!(mine[1].name, "Дом");
        assert_eq!((mine[1].x, mine[1].z), (6.0, 11.0));
        assert_eq!(mine[1].world, "world");
    }

    #[test]
    fn a_player_without_claims_gets_an_empty_list() {
        assert!(claims_of(vec![claim(1, "Дом", "Kot", &[(0.0, 0.0)])], "Nobody").is_empty());
    }
}
