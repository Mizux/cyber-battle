use std::collections::HashMap;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

const TEXT_CSV: &str = include_str!("../text/text.csv");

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

        let mut reader = csv::ReaderBuilder::new()
            .has_headers(true)
            .from_reader(TEXT_CSV.as_bytes());

        for record in reader.records().flatten() {
            if let (Some(k), Some(v_en), Some(v_es)) =
                (record.get(0), record.get(1), record.get(2))
            {
                // Godot keeps first or overwrites duplicate keys; both duplicates in text.csv have identical values.
                en.insert(k.to_string(), v_en.to_string());
                es.insert(k.to_string(), v_es.to_string());
            }
        }

        Self { locale, en, es }
    }

    pub fn tr<'a>(&'a self, key: &'a str) -> &'a str {
        let map = match self.locale {
            Locale::En => &self.en,
            Locale::Es => &self.es,
        };
        map.get(key).map(|s| s.as_str()).unwrap_or(key)
    }

    pub fn set_locale(&mut self, locale: Locale) {
        self.locale = locale;
    }
}
