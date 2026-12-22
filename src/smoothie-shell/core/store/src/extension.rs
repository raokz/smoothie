use std::collections::BTreeSet;
use std::collections::HashMap;

use serde_json::Value;
use smoothie_ext::util::is_extension_package;
use smoothie_store_catalog::AppIndex;
use smoothie_store_catalog::CatalogError;

use crate::pages::Pages;

impl Pages<'_> {
    pub(crate) fn extensions(&self) -> Result<Vec<Value>, CatalogError> {
        let mut catalog_apps: HashMap<&str, AppIndex> = HashMap::new();
        for index in self.catalog.app_indexes() {
            let package = self.catalog.app(index)?.package;
            if is_extension_package(package) {
                catalog_apps.entry(package).or_insert(index);
            }
        }
        let packages = &self.live.packages;
        let live = packages
            .all_available()
            .map(|package| package.name)
            .chain(packages.all_installed().map(|package| package.name))
            .filter(|name| is_extension_package(name));
        let names: BTreeSet<&str> = catalog_apps.keys().copied().chain(live).collect();
        let mut rows = Vec::new();
        for name in names {
            rows.push(match catalog_apps.get(name) {
                Some(&index) => self.app_row(index)?,
                None => self.package_row(name)?,
            });
        }
        rows.sort_by_cached_key(|row| row["name"].as_str().unwrap_or_default().to_lowercase());
        Ok(rows)
    }
}
