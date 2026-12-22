use std::path::{Path, PathBuf};
use std::{env, fs, process};

use serde_json::{Value, json};
use smoothie_fetch::http::{Http, HttpErr};

use super::lyrics::{Track, find_lyrics};
use super::text::Names;

const LENGTH: f64 = 218.0;
const NOW: f64 = 1_794_600_000.0;

struct Answers {
    online: bool,
    lrclib: Value,
    netease_length_ms: i64,
    netease_lrc: &'static str,
}

impl Http for Answers {
    fn get(&self, url: &str) -> Result<Vec<u8>, HttpErr> {
        if !self.online {
            return Err(HttpErr::Offline("no network".into()));
        }
        let answer = if url.contains("lrclib.net") {
            self.lrclib.clone()
        } else if url.contains("search/get") {
            json!({"result": {"songs": [{
                "id": 1,
                "name": "Love Me Not",
                "duration": self.netease_length_ms,
                "artists": [{"name": "Alice Example"}],
            }]}})
        } else if url.contains("song/lyric") {
            json!({"lrc": {"lyric": self.netease_lrc}})
        } else {
            return Err(HttpErr::Status(404));
        };
        Ok(answer.to_string().into_bytes())
    }

    fn get_with_secret_header(&self, url: &str, _header: &str) -> Result<Vec<u8>, HttpErr> {
        self.get(url)
    }
}

struct Cache(PathBuf);

impl Cache {
    fn new(tag: &str) -> Cache {
        let dir = env::temp_dir().join(format!("smoothie-core-mistimed-{tag}-{}", process::id()));
        fs::create_dir_all(&dir).unwrap();
        Cache(dir)
    }
}

impl Drop for Cache {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            log::debug!("removing {}: {e}", self.0.display());
        }
    }
}

fn entry(duration: f64, synced: &str) -> Value {
    json!({
        "artistName": "Alice Example",
        "duration": duration,
        "syncedLyrics": synced,
        "plainLyrics": "first line\nlast line",
    })
}

fn past_its_end() -> Value {
    entry(217.0, "[00:00.00]first line\n[04:20.20]last line")
}

fn found(answers: &Answers, cache: &Path) -> Value {
    let track = Track {
        names: Names {
            title: "Love Me Not",
            artist: "Alice Example",
            url: "",
            album: "",
        },
        length: LENGTH,
    };
    find_lyrics(answers, cache, &track, NOW).lyrics.unwrap()
}

fn lrclib_only(entries: Value) -> Answers {
    Answers {
        online: true,
        lrclib: entries,
        netease_length_ms: 260_000,
        netease_lrc: "",
    }
}

#[test]
fn another_entry_that_holds_together_is_taken() {
    let cache = Cache::new("entry");
    let good = entry(215.0, "[00:16.80]first line\n[03:20.00]last line");
    let lyrics = found(&lrclib_only(json!([past_its_end(), good])), &cache.0);
    assert_eq!(
        lyrics["synced"],
        json!([[16.8, "first line"], [200.0, "last line"]])
    );
}

#[test]
fn netease_lines_stand_in_when_their_version_fits() {
    let cache = Cache::new("netease");
    let answers = Answers {
        online: true,
        lrclib: json!([past_its_end()]),
        netease_length_ms: 217_000,
        netease_lrc: "[00:16.80]first line\n[03:20.00]last line",
    };
    assert_eq!(
        found(&answers, &cache.0)["synced"],
        json!([[16.8, "first line"], [200.0, "last line"]])
    );
}

#[test]
fn the_words_stay_as_plain_text_when_no_timing_fits() {
    let cache = Cache::new("plain");
    let answers = Answers {
        online: true,
        lrclib: json!([past_its_end()]),
        netease_length_ms: 213_466,
        netease_lrc: "[00:16.80]first line\n[03:20.00]last line",
    };
    assert_eq!(
        found(&answers, &cache.0),
        json!({"plain": ["first line", "last line"]})
    );
}

fn cache_mistimed_lyrics(cache: &Path) {
    let good = entry(217.0, "[00:16.80]first line\n[03:20.00]last line");
    found(&lrclib_only(json!([good])), cache);
    let file = fs::read_dir(cache.join("lyrics"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.file_name().unwrap() != "plays.json")
        .unwrap();
    let bad = json!({"synced": [[0.0, "first line"], [260.2, "last line"]], "duration": 217.0});
    fs::write(&file, json!({"lyrics": bad, "at": NOW}).to_string()).unwrap();
}

#[test]
fn a_mistimed_cached_answer_is_looked_up_again() {
    let cache = Cache::new("cached");
    cache_mistimed_lyrics(&cache.0);
    let good = entry(217.0, "[00:17.00]first line\n[03:21.00]last line");
    let lyrics = found(&lrclib_only(json!([good])), &cache.0);
    assert_eq!(
        lyrics["synced"],
        json!([[17.0, "first line"], [201.0, "last line"]])
    );
}

#[test]
fn a_mistimed_cached_answer_keeps_its_words_while_offline() {
    let cache = Cache::new("offline");
    cache_mistimed_lyrics(&cache.0);
    let offline = Answers {
        online: false,
        ..lrclib_only(Value::Null)
    };
    assert_eq!(
        found(&offline, &cache.0),
        json!({"plain": ["first line", "last line"]})
    );
}

#[test]
fn an_end_marker_past_the_song_still_counts_as_synced() {
    let cache = Cache::new("marker");
    let marked = entry(
        217.0,
        "[00:16.80]first line\n[03:36.50]last line\n[03:38.40]",
    );
    let lyrics = found(&lrclib_only(json!([marked])), &cache.0);
    assert_eq!(lyrics["synced"][1], json!([216.5, "last line"]));
}

#[test]
fn netease_lines_past_their_own_length_are_not_used() {
    let cache = Cache::new("netease-past");
    let answers = Answers {
        online: true,
        lrclib: json!([past_its_end()]),
        netease_length_ms: 217_000,
        netease_lrc: "[00:16.80]first line\n[03:50.00]last line",
    };
    assert_eq!(
        found(&answers, &cache.0),
        json!({"plain": ["first line", "last line"]})
    );
}
