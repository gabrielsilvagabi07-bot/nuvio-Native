//! Install-local Home shelf choices. Catalog keys survive addon ordering changes.
use super::{CatalogInfo, Shim};
use plx_nuvio_store::{Store, Table};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

const KEY: &str = "home_rows";

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub(super) struct HomeRows {
    pub(super) limit: Option<usize>,
    pub(super) visibility: HashMap<String, bool>,
}

impl HomeRows {
    pub(super) fn read(store: &Store) -> Self {
        store
            .get(Table::InstallPrefs, KEY)
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    fn visible(&self, key: &str, default: bool) -> bool {
        self.visibility.get(key).copied().unwrap_or(default)
    }
}

impl Shim {
    // Borrow the current manifest inventory only on the settings worker, warm worker or HTTP
    // handler. While a profile switches, use its cached Home declarations instead of the old
    // profile's candidate list.
    fn home_candidates(&self, defaults: &[CatalogInfo]) -> Vec<CatalogInfo> {
        if self.switching_profiles() {
            return defaults.to_vec();
        }
        self.backend.home_candidates()
    }

    /// Retain the per-profile order before applying the install-wide limit.
    pub(super) fn selected_home_rows(&self) -> Vec<CatalogInfo> {
        let mut rows = self.catalog_list();
        let prefs = self.home_rows.lock().unwrap_or_else(|e| e.into_inner()).clone();
        rows.retain(|row| prefs.visible(&row.key, true));
        if !self.switching_profiles() && prefs.visibility.values().any(|shown| *shown) {
            let profile = self.home_catalog_prefs();
            for candidate in self.backend.home_candidates() {
                if prefs.visible(&candidate.key, false)
                    && !profile.hides(&candidate.key)
                    && !rows.iter().any(|row| row.key == candidate.key)
                {
                    rows.push(candidate);
                }
            }
        }
        rows.truncate(prefs.limit.unwrap_or(usize::MAX));
        rows
    }

    pub fn home_rows_settings(&self) -> (Option<usize>, Vec<(String, String, bool)>) {
        let defaults = self.catalog_list();
        let candidates = self.home_candidates(&defaults);
        let defaults: HashSet<_> = defaults.iter().map(|c| c.key.as_str()).collect();
        let prefs = self.home_rows.lock().unwrap_or_else(|e| e.into_inner());
        let mut seen = HashSet::new();
        let rows = candidates
            .into_iter()
            .filter(|c| seen.insert(c.key.clone()))
            .map(|c| {
                let visible = prefs.visible(&c.key, defaults.contains(c.key.as_str()));
                (c.key, c.title, visible)
            })
            .collect();
        (prefs.limit, rows)
    }

    pub fn set_home_row_limit(&self, limit: Option<usize>) -> bool {
        self.save_home_rows(|prefs| prefs.limit = limit)
    }

    pub fn set_home_row_visible(&self, key: String, visible: bool) -> bool {
        let defaults = self.catalog_list();
        if self.switching_profiles()
            || !self.home_candidates(&defaults).iter().any(|c| c.key == key)
        {
            return false;
        }
        let default = defaults.iter().any(|c| c.key == key);
        self.save_home_rows(|prefs| {
            if visible == default {
                prefs.visibility.remove(&key);
            } else {
                prefs.visibility.insert(key, visible);
            }
        })
    }

    fn save_home_rows(&self, update: impl FnOnce(&mut HomeRows)) -> bool {
        self.store().is_some_and(|store| self.save_home_rows_in(store, update))
    }

    pub(super) fn save_home_rows_in(
        &self,
        store: &Store,
        update: impl FnOnce(&mut HomeRows),
    ) -> bool {
        let mut prefs = self.home_rows.lock().unwrap_or_else(|e| e.into_inner());
        let mut next = prefs.clone();
        update(&mut next);
        let Ok(bytes) = serde_json::to_vec(&next) else {
            return false;
        };
        if store.put(Table::InstallPrefs, KEY, &bytes).is_err() {
            return false;
        }
        *prefs = next;
        self.bump_content();
        true
    }
}
