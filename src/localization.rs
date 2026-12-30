use std::collections::HashMap;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::save_data::SaveData;

pub(super) fn plugin(app: &mut App) {
    if !app.world().contains_resource::<Localization>() {
        let locale = app
            .world()
            .get_resource::<SaveData>()
            .map(|s| s.locale)
            .unwrap_or_default();
        app.insert_resource(Localization::new(locale));
    }
}

const MENU_EN: &str = include_str!("../assets/locale/en/menu.toml");
const ASSETS_EN: &str = include_str!("../assets/locale/en/assets.toml");
const MENU_ES: &str = include_str!("../assets/locale/es/menu.toml");
const ASSETS_ES: &str = include_str!("../assets/locale/es/assets.toml");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Locale {
    #[default]
    En,
    Es,
}

impl Locale {
    #[allow(dead_code)]
    pub fn code(self) -> &'static str {
        match self {
            Locale::En => "en",
            Locale::Es => "es",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Locale::En => "English",
            Locale::Es => "Español",
        }
    }
}

#[derive(Resource, Debug, Clone)]
pub struct Localization {
    pub locale: Locale,
    en: HashMap<String, String>,
    es: HashMap<String, String>,
}

impl Default for Localization {
    fn default() -> Self {
        Self::new(Locale::En)
    }
}

impl Localization {
    pub fn new(locale: Locale) -> Self {
        let mut en = HashMap::new();
        let mut es = HashMap::new();

        Self::load_toml_str(MENU_EN, &mut en);
        Self::load_toml_str(ASSETS_EN, &mut en);
        Self::load_toml_str(MENU_ES, &mut es);
        Self::load_toml_str(ASSETS_ES, &mut es);

        Self { locale, en, es }
    }

    fn load_toml_str(content: &str, map: &mut HashMap<String, String>) {
        let Ok(value) = content.parse::<toml::Value>() else {
            warn!("Failed to parse TOML localization content");
            return;
        };
        Self::flatten_value(&value, None, map);
    }

    fn flatten_value(value: &toml::Value, prefix: Option<&str>, map: &mut HashMap<String, String>) {
        match value {
            toml::Value::Table(table) => {
                for (k, v) in table {
                    let next_prefix = match prefix {
                        Some(p) => format!("{p}.{k}"),
                        None => k.clone(),
                    };
                    if let toml::Value::String(s) = v {
                        map.insert(k.clone(), s.clone());
                        map.insert(next_prefix, s.clone());
                    } else {
                        Self::flatten_value(v, Some(&next_prefix), map);
                    }
                }
            }
            toml::Value::String(s) => {
                if let Some(p) = prefix {
                    map.insert(p.to_string(), s.clone());
                }
            }
            _ => {}
        }
    }

    pub fn tr<'a>(&'a self, key: &'a str) -> &'a str {
        let map = match self.locale {
            Locale::En => &self.en,
            Locale::Es => &self.es,
        };
        map.get(key).map(|s| s.as_str()).unwrap_or(key)
    }

    #[cfg(test)]
    pub fn keys(&self, locale: Locale) -> impl Iterator<Item = &String> {
        let map = match locale {
            Locale::En => &self.en,
            Locale::Es => &self.es,
        };
        map.keys()
    }

    #[cfg(test)]
    pub fn has_key(&self, locale: Locale, key: &str) -> bool {
        let map = match locale {
            Locale::En => &self.en,
            Locale::Es => &self.es,
        };
        map.contains_key(key)
    }

    pub fn set_locale(&mut self, locale: Locale) {
        self.locale = locale;
    }
}
