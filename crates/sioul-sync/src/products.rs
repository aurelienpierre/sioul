// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! "Look it up" (docs/supplies.md, "Look it up"): a product's name, its
//! packaging and a small picture asked of Open Food Facts and its three
//! sisters (Open Beauty Facts, Open Pet Food Facts, Open Products Facts),
//! only when the person presses the button. One call reaches all four
//! (`product_type=all`: the server sends it on to the sister that holds the
//! code). What leaves the device: the EAN in the address, Sioul's name and
//! version, and the device's IP address, which Open Food Facts keeps three
//! years (its privacy policy, read 4 December 2026). No account, no cookie.
//! The data is the Open Database License's, each product's contents the
//! Database Contents License's, pictures CC BY-SA: credited where shown.

use crate::http::{Policy, Said};
use std::time::Duration;

/// The one address asked: v3, every sister (openfoodfacts.github.io/openfoodfacts-server/api/, read 4 December 2026).
const ENDPOINT: &str = "https://world.openfoodfacts.org/api/v3/product/";
/// The fields asked for, nothing more.
const FIELDS: &str = "product_name,brands,quantity,image_front_small_url,product_type";
/// A picture is small (200 pixels a side): more than this is not taken.
const PICTURE_BYTES: u64 = 300_000;
/// Why a medicine's code is not asked: what one takes stays on the device.
pub const MEDICINE: &str = "a medicine's code is never sent";

/// What a lookup found.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Found {
    /// Its name, its brand before it when the name lacks it.
    pub name: String,
    /// Its quantity, as the base writes it ("500 g", "x 10").
    pub packaging: String,
    /// Its small front picture, as a `data:` address; "" none.
    pub picture: String,
    /// Which base holds it: "Open Food Facts", "Open Beauty Facts"…
    pub source: String,
}

fn agent() -> ureq::Agent {
    crate::http::agent(Said::new("products"), Policy::new().timeout_global(Some(Duration::from_secs(20))).http_status_as_error(false).https_only(true).max_redirects(3))
}

/// The product of `gtin`, asked of the four bases in one call; none when
/// none knows it. Only a product's GTIN may be given (`barcodes::Reading::can_look_up`):
/// a medicine's code (`barcodes::is_medicine`) is refused before anything leaves.
pub fn look_up(gtin: &str) -> Result<Option<Found>, String> {
    let code: String = gtin.chars().filter(char::is_ascii_digit).collect();
    if sioul_core::barcodes::gtin(&code).is_none() {
        return Err(format!("{gtin}: not an EAN"));
    }
    if sioul_core::barcodes::is_medicine(&code) {
        return Err(MEDICINE.to_string());
    }
    let mut answer = agent()
        .get(&format!("{ENDPOINT}{code}"))
        .query("product_type", "all")
        .query("fields", FIELDS)
        .header("User-Agent", crate::suggest::AGENT)
        .header("Accept", "application/json")
        .call()
        .map_err(|e| e.to_string())?;
    let status = answer.status().as_u16();
    let text = answer.body_mut().with_config().limit(1_000_000).read_to_string().map_err(|e| e.to_string())?;
    if status == 404 {
        return Ok(None);
    }
    if status != 200 {
        return Err(format!("Open Food Facts: {status}"));
    }
    let Some(mut found) = parse(&text) else { return Ok(None) };
    if let Some(address) = picture_address(&text) {
        found.picture = picture(&address).unwrap_or_default();
    }
    Ok(Some(found))
}

/// What an answer says; none when it found no product.
pub fn parse(text: &str) -> Option<Found> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let product = value.get("product")?;
    let field = |key: &str| product.get(key).and_then(serde_json::Value::as_str).map(str::trim).unwrap_or("").to_string();
    let (name, brands, quantity) = (field("product_name"), field("brands"), field("quantity"));
    if name.is_empty() && brands.is_empty() && quantity.is_empty() {
        return None;
    }
    let brand = brands.split(',').next().unwrap_or("").trim().to_string();
    let name = if brand.is_empty() || name.to_lowercase().contains(&brand.to_lowercase()) { name } else if name.is_empty() { brand } else { format!("{brand} {name}") };
    let source = match field("product_type").as_str() {
        "beauty" => "Open Beauty Facts",
        "petfood" => "Open Pet Food Facts",
        "product" => "Open Products Facts",
        _ => "Open Food Facts",
    };
    Some(Found { name, packaging: quantity, picture: String::new(), source: source.to_string() })
}

/// The small picture's address, when it is one of the four bases' own.
fn picture_address(text: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let address = value.get("product")?.get("image_front_small_url")?.as_str()?.to_string();
    let host = address.strip_prefix("https://")?.split('/').next()?.to_string();
    ["openfoodfacts.org", "openbeautyfacts.org", "openpetfoodfacts.org", "openproductsfacts.org"].iter().any(|base| host == *base || host.ends_with(&format!(".{base}"))).then_some(address)
}

/// The picture at `address`, as a `data:` address; none when it is no
/// small JPEG, PNG or WebP.
fn picture(address: &str) -> Option<String> {
    use base64::Engine as _;
    let mut answer = agent().get(address).header("User-Agent", crate::suggest::AGENT).call().ok()?;
    if answer.status().as_u16() != 200 {
        return None;
    }
    let kind = answer.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").split(';').next().unwrap_or("").trim().to_string();
    if !["image/jpeg", "image/png", "image/webp"].contains(&kind.as_str()) {
        return None;
    }
    let bytes = answer.body_mut().with_config().limit(PICTURE_BYTES).read_to_vec().ok()?;
    Some(format!("data:{kind};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_gives_a_name_with_its_brand_and_its_packaging() {
        // Invented, in the shape of the v3 answer.
        let text = r#"{"code":"4006381333931","product":{"product_name":"Kraft envelopes C5","brands":"Papeterie Exemple, Other","quantity":"100 pieces","product_type":"product","image_front_small_url":"https://images.openfoodfacts.org/images/products/400/638/133/3931/front_fr.3.200.jpg"},"result":{"id":"product_found"},"status":"success"}"#;
        let found = parse(text).unwrap();
        assert_eq!(found.name, "Papeterie Exemple Kraft envelopes C5");
        assert_eq!((found.packaging.as_str(), found.source.as_str()), ("100 pieces", "Open Products Facts"));
        assert!(picture_address(text).is_some(), "the base's own picture");
        assert!(picture_address(&text.replace("images.openfoodfacts.org", "example.com")).is_none(), "never a picture from elsewhere");
        assert!(parse(r#"{"result":{"id":"product_not_found"},"status":"failure"}"#).is_none());
    }

    /// A medicine's code (a CIP13, prefix 3400) is refused before any request is made.
    #[test]
    fn a_medicine_s_code_is_refused_before_anything_leaves() {
        assert_eq!(look_up("3400930000120"), Err(MEDICINE.to_string()));
        assert_eq!(look_up("0 3400930 000120"), Err(MEDICINE.to_string()));
    }
}
