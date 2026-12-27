//! The saved look of the weekend post.

use skali_module_api::serde::{Deserialize, Serialize};
use skali_module_api::serde_json::{self, json, Value};
use skali_module_api::sqlx::{self, PgPool};

use super::auto;
use super::look::{self, Given, Look, LookError, LookInput};

/// The settings of the look as the routes take, answer and store them. A
/// number is kept as written, so that one that is not a number is refused and
/// not taken for the default.
#[derive(Debug, Serialize, Deserialize)]
#[serde(crate = "skali_module_api::serde", default)]
pub struct Fields {
    pub area_left: Value,
    pub area_top: Value,
    pub area_width: Value,
    pub area_height: Value,
    pub font: String,
    pub colour1: String,
    pub colour2: String,
    pub text_colour: String,
    /// Comma-separated.
    pub team_prefixes: String,
    pub panel_colour: String,
    pub panel_opacity: Value,
    pub opponent_weight: String,
    pub row_spacing: Value,
    pub heading_size: Value,
    pub date_weight: String,
    pub auto_adjust: bool,
}

impl Default for Fields {
    fn default() -> Fields {
        let look = Look::default();
        Fields {
            area_left: json!(look.area.left),
            area_top: json!(look.area.top),
            area_width: json!(look.area.width),
            area_height: json!(look.area.height),
            font: look.font.family().to_string(),
            colour1: look.colour1,
            colour2: look.colour2,
            text_colour: look.text_colour,
            team_prefixes: look.team_prefixes.join(", "),
            panel_colour: look.panel_colour,
            panel_opacity: json!(look.panel_opacity),
            opponent_weight: look.opponent_weight.name().to_string(),
            row_spacing: json!(look.row_spacing),
            heading_size: json!(look.heading_size),
            date_weight: look.date_weight.name().to_string(),
            auto_adjust: true,
        }
    }
}

/// A number as `validate` reads it.
fn written(number: &Value) -> String {
    match number {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

impl Fields {
    /// A look as it is stored. One saved before there was auto-adjust is not a
    /// new look, and keeps its own areas and weights.
    fn stored(written: &str) -> Result<Fields, serde_json::Error> {
        let stored: Value = serde_json::from_str(written)?;
        let auto_adjust = stored["auto_adjust"].as_bool().unwrap_or(false);
        Ok(Fields {
            auto_adjust,
            ..serde_json::from_value(stored)?
        })
    }

    /// The look of these fields, with what `over` gives in their place.
    pub fn look(&self, over: LookInput) -> Result<Look, LookError> {
        let area = [
            &self.area_left,
            &self.area_top,
            &self.area_width,
            &self.area_height,
        ]
        .map(written)
        .join(",");
        let [panel_opacity, row_spacing, heading_size] =
            [&self.panel_opacity, &self.row_spacing, &self.heading_size].map(written);
        let given = Given {
            row_spacing: over.row_spacing.is_some(),
            heading_size: over.heading_size.is_some(),
        };
        let look = look::validate(LookInput {
            area: over.area.or(Some(&area)),
            font: over.font.or(Some(&self.font)),
            colour1: over.colour1.or(Some(&self.colour1)),
            colour2: over.colour2.or(Some(&self.colour2)),
            text_colour: over.text_colour.or(Some(&self.text_colour)),
            team_prefixes: over.team_prefixes.or(Some(&self.team_prefixes)),
            panel_colour: over.panel_colour.or(Some(&self.panel_colour)),
            panel_opacity: over.panel_opacity.or(Some(&panel_opacity)),
            opponent_weight: over.opponent_weight.or(Some(&self.opponent_weight)),
            row_spacing: over.row_spacing.or(Some(&row_spacing)),
            heading_size: over.heading_size.or(Some(&heading_size)),
            date_weight: over.date_weight.or(Some(&self.date_weight)),
            auto_adjust: over.auto_adjust || self.auto_adjust,
            area_many: over.area_many,
        })?;
        // The fields are checked as written, used or not
        let mut look = Look { given, ..look };
        if look.auto_adjust {
            auto::standard(&mut look, &over);
        }
        Ok(look)
    }
}

/// The saved look, or the default one.
pub async fn load(db: &PgPool) -> Result<Fields, sqlx::Error> {
    Ok(saved(db).await?.unwrap_or_default())
}

/// The saved look; `None` when none is saved.
pub async fn saved(db: &PgPool) -> Result<Option<Fields>, sqlx::Error> {
    let stored: Option<Option<String>> =
        sqlx::query_scalar("SELECT look::text FROM calendar.post_settings WHERE id = 1")
            .fetch_optional(db)
            .await?;
    stored
        .flatten()
        .map(|stored| Fields::stored(&stored).map_err(|error| sqlx::Error::Decode(error.into())))
        .transpose()
}

pub async fn save(db: &PgPool, fields: &Fields) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO calendar.post_settings (id, look) VALUES (1, $1::jsonb)
         ON CONFLICT (id) DO UPDATE SET look = excluded.look, updated_at = now()",
    )
    .bind(json!(fields).to_string())
    .execute(db)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_look_saved_before_auto_adjust_keeps_it_off() {
        let stored = Fields::stored(r#"{"font": "Oswald"}"#).unwrap();

        assert!(!stored.auto_adjust);
    }
}
