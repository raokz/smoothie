use std::collections::BTreeMap;
use std::path::PathBuf;

use toml_edit::{Item, Table, TableLike};

use super::keys::{
    FAVOURITES, PICK, YOUR_PICTURE_NAME, YOUR_PICTURE_PATH, YOUR_PICTURE_STRENGTH, YOURS,
};
use super::types::YourPicture;

pub(super) fn text_in(table: Option<&Table>, key: &str) -> Option<String> {
    table?.get(key)?.as_str().map(String::from)
}

pub(super) fn texts_in(table: Option<&Table>, key: &str) -> Vec<String> {
    table
        .and_then(|table| table.get(key))
        .and_then(Item::as_array)
        .map(|texts| {
            texts
                .iter()
                .filter_map(|text| text.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

pub(super) fn favourites_in(wallpaper: Option<&Table>) -> BTreeMap<String, Vec<String>> {
    let Some(favourites) = wallpaper
        .and_then(|table| table.get(FAVOURITES))
        .and_then(Item::as_table)
    else {
        return BTreeMap::new();
    };
    favourites
        .iter()
        .filter_map(|(scheme, urls)| {
            let urls: Vec<String> = urls
                .as_array()?
                .iter()
                .filter_map(|url| url.as_str().map(String::from))
                .collect();
            Some((scheme.to_string(), urls))
        })
        .collect()
}

fn your_picture_of(picture: &dyn TableLike) -> Option<YourPicture> {
    Some(YourPicture {
        path: PathBuf::from(picture.get(YOUR_PICTURE_PATH)?.as_str()?),
        name: picture.get(YOUR_PICTURE_NAME)?.as_str()?.to_string(),
        strength: picture
            .get(YOUR_PICTURE_STRENGTH)
            .and_then(number_of)
            .filter(|strength| (0.0..=1.0).contains(strength)),
    })
}

pub(super) fn your_pictures_in(wallpaper: Option<&Table>) -> Option<Vec<YourPicture>> {
    let Some(listed) = wallpaper.and_then(|table| table.get(YOURS)) else {
        return Some(Vec::new());
    };
    if let Some(tables) = listed.as_array_of_tables() {
        return tables
            .iter()
            .map(|picture| your_picture_of(picture))
            .collect();
    }
    listed
        .as_array()?
        .iter()
        .map(|picture| your_picture_of(picture.as_inline_table()?))
        .collect()
}

pub(super) fn picks_in(sounds: Option<&Table>) -> BTreeMap<String, String> {
    let Some(picks) = sounds
        .and_then(|table| table.get(PICK))
        .and_then(Item::as_table)
    else {
        return BTreeMap::new();
    };
    picks
        .iter()
        .filter_map(|(event, pick)| Some((event.to_string(), pick.as_str()?.to_string())))
        .collect()
}

pub(super) fn flags_of(table: &Table) -> BTreeMap<String, bool> {
    table
        .iter()
        .filter_map(|(name, flag)| Some((name.to_string(), flag.as_bool()?)))
        .collect()
}

pub(super) fn flags_under(table: Option<&Table>, key: &str) -> BTreeMap<String, bool> {
    table
        .and_then(|table| table.get(key))
        .and_then(Item::as_table)
        .map_or_else(BTreeMap::new, flags_of)
}

pub(super) fn number_in(table: Option<&Table>, key: &str) -> Option<f64> {
    number_of(table?.get(key)?)
}

fn number_of(value: &Item) -> Option<f64> {
    value
        .as_float()
        .or_else(|| value.as_integer().map(|whole| whole as f64))
}

pub(super) fn integer_in(table: Option<&Table>, key: &str) -> Option<i64> {
    table?.get(key)?.as_integer()
}

pub(super) fn flag_in(table: Option<&Table>, key: &str) -> Option<bool> {
    table?.get(key)?.as_bool()
}

pub(super) fn integers_in(table: Option<&Table>) -> BTreeMap<String, i64> {
    let Some(table) = table else {
        return BTreeMap::new();
    };
    table
        .iter()
        .filter_map(|(key, item)| Some((key.to_string(), item.as_integer()?)))
        .collect()
}
