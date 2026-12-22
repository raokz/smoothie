use std::env;
use std::fs;
use std::path::PathBuf;
use std::process;
use std::time::Duration;

use tokio::io::AsyncBufReadExt;
use tokio::io::AsyncWriteExt;
use tokio::io::BufReader;
use tokio::net::UnixListener;
use tokio::sync::mpsc;
use tokio::time;

use super::*;
use crate::util::viewers::{Use, Viewer};

const ANSWERED_WITHIN: Duration = Duration::from_secs(5);

struct FakeBrowser {
    browser: Browser,
    tell: mpsc::UnboundedSender<String>,
}

fn fake_browser(name: &str, pid: u32) -> FakeBrowser {
    let folder = env::temp_dir().join(format!("smoothie-browser-sites-{}-{name}", process::id()));
    fs::create_dir_all(&folder).unwrap();
    let socket: PathBuf = folder.join(format!("{pid}.sock"));
    fs::remove_file(&socket).ok();
    let listener = UnixListener::bind(&socket).unwrap();
    let (tell, mut lines) = mpsc::unbounded_channel::<String>();
    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let (reading, mut writing) = stream.into_split();
        let mut asked = String::new();
        BufReader::new(reading).read_line(&mut asked).await.unwrap();
        assert_eq!(asked, "sharing\n");
        while let Some(line) = lines.recv().await {
            writing
                .write_all(format!("{line}\n").as_bytes())
                .await
                .unwrap();
        }
    });
    FakeBrowser {
        browser: Browser { pid, socket },
        tell,
    }
}

fn zen_using(browser: &Browser) -> Use {
    let viewer = Viewer::named("Zen".to_string(), None);
    Use {
        viewer: Viewer {
            browser: Some(browser.clone()),
            ..viewer
        },
        on: vec!["mic".to_string()],
    }
}

async fn told(sites: &mut BrowserSites) {
    time::timeout(ANSWERED_WITHIN, sites.changed())
        .await
        .expect("the browser's line arrives");
}

fn shown(uses: &[Use]) -> Vec<(String, Vec<String>)> {
    uses.iter()
        .map(|using| {
            let tabs = using.viewer.site.as_ref().map(|site| site.tabs.clone());
            (using.viewer.key.clone(), tabs.unwrap_or_default())
        })
        .collect()
}

#[tokio::test]
async fn each_site_using_the_device_is_a_row_and_one_site_in_two_tabs_is_one() {
    let fake = fake_browser("rows", process::id());
    let mut sites = BrowserSites::new(Device::Microphone);
    let uses = [zen_using(&fake.browser)];
    sites.follow(uses.iter().map(|using| &using.viewer));
    fake.tell
        .send(
            [
                r#"{"sharing": ["#,
                r#"{"site": "meet.example.org", "tab": "1", "microphone": true},"#,
                r#"{"site": "meet.example.org", "tab": "4", "microphone": true},"#,
                r#"{"site": "radio.example.org", "tab": "2", "microphone": true},"#,
                r#"{"site": "cam.example.org", "tab": "3", "camera": true}]}"#,
            ]
            .concat(),
        )
        .unwrap();
    told(&mut sites).await;
    assert_eq!(
        shown(&sites.named(&uses)),
        [
            ("zen/meet.example.org".into(), vec!["1".into(), "4".into()]),
            ("zen/radio.example.org".into(), vec!["2".into()]),
        ]
    );
}

#[tokio::test]
async fn a_site_row_carries_the_favicon_any_of_its_tabs_has() {
    let fake = fake_browser("icons", process::id());
    let mut sites = BrowserSites::new(Device::Camera);
    let uses = [zen_using(&fake.browser)];
    sites.follow(uses.iter().map(|using| &using.viewer));
    fake.tell
        .send(
            [
                r#"{"sharing": ["#,
                r#"{"site": "meet.example.org", "tab": "1", "icon": null, "camera": true},"#,
                r#"{"site": "meet.example.org", "tab": "4", "icon": "data:image/png;base64,AA==", "camera": true},"#,
                r#"{"site": "cam.example.org", "tab": "3", "camera": true}]}"#,
            ]
            .concat(),
        )
        .unwrap();
    told(&mut sites).await;
    let rows: Vec<serde_json::Value> = sites
        .named(&uses)
        .iter()
        .map(|using| using.viewer.to_json())
        .collect();
    assert_eq!(rows[0]["site_icon"], "data:image/png;base64,AA==");
    assert_eq!(rows[1]["site_icon"], serde_json::Value::Null);
    assert_eq!(rows[0]["icon"], uses[0].viewer.to_json()["icon"]);
}

#[tokio::test]
async fn a_private_page_keeps_the_browsers_own_row() {
    let fake = fake_browser("private", process::id());
    let mut sites = BrowserSites::new(Device::Microphone);
    let uses = [zen_using(&fake.browser)];
    sites.follow(uses.iter().map(|using| &using.viewer));
    fake.tell
        .send(r#"{"sharing": [{"site": null, "tab": null, "microphone": true}]}"#.to_string())
        .unwrap();
    told(&mut sites).await;
    assert_eq!(shown(&sites.named(&uses)), [("zen".into(), vec![])]);
}

#[tokio::test]
async fn sites_stay_named_while_the_device_is_still_held_after_the_browser_lets_go() {
    let fake = fake_browser("held", process::id());
    let mut sites = BrowserSites::new(Device::Microphone);
    let uses = [zen_using(&fake.browser)];
    sites.follow(uses.iter().map(|using| &using.viewer));
    let meet = r#"{"sharing": [{"site": "meet.example.org", "tab": "1", "microphone": true}]}"#;
    fake.tell.send(meet.to_string()).unwrap();
    told(&mut sites).await;
    assert_eq!(sites.named(&uses)[0].viewer.key, "zen/meet.example.org");
    fake.tell.send(r#"{"sharing": []}"#.to_string()).unwrap();
    told(&mut sites).await;
    assert_eq!(sites.named(&uses)[0].viewer.key, "zen/meet.example.org");
    sites.follow(std::iter::empty());
    sites.follow(uses.iter().map(|using| &using.viewer));
    assert_eq!(sites.named(&uses)[0].viewer.key, "zen");
}

#[tokio::test]
async fn a_socket_another_process_serves_names_no_site() {
    let fake = fake_browser("impostor", 1);
    let mut sites = BrowserSites::new(Device::Microphone);
    let uses = [zen_using(&fake.browser)];
    sites.follow(uses.iter().map(|using| &using.viewer));
    let meet = r#"{"sharing": [{"site": "meet.example.org", "tab": "1", "microphone": true}]}"#;
    fake.tell.send(meet.to_string()).ok();
    time::timeout(ANSWERED_WITHIN, sites.changed())
        .await
        .unwrap();
    assert_eq!(shown(&sites.named(&uses)), [("zen".into(), vec![])]);
}

#[tokio::test]
async fn a_browser_that_hung_up_is_asked_again_after_a_while() {
    let folder = env::temp_dir().join(format!("smoothie-browser-sites-{}-again", process::id()));
    fs::create_dir_all(&folder).unwrap();
    let socket = folder.join(format!("{}.sock", process::id()));
    fs::remove_file(&socket).ok();
    let listener = UnixListener::bind(&socket).unwrap();
    tokio::spawn(async move {
        let (first, _) = listener.accept().await.unwrap();
        drop(first);
        let (second, _) = listener.accept().await.unwrap();
        let (reading, mut writing) = second.into_split();
        let mut asked = String::new();
        BufReader::new(reading).read_line(&mut asked).await.unwrap();
        let meet = r#"{"sharing": [{"site": "meet.example.org", "tab": "1", "microphone": true}]}"#;
        writing
            .write_all(format!("{meet}\n").as_bytes())
            .await
            .unwrap();
        std::future::pending::<()>().await;
    });
    let browser = Browser {
        pid: process::id(),
        socket,
    };
    let mut sites = BrowserSites::new(Device::Microphone);
    let uses = [zen_using(&browser)];
    sites.follow(uses.iter().map(|using| &using.viewer));
    time::timeout(ANSWERED_WITHIN, sites.changed())
        .await
        .unwrap();
    sites.follow(uses.iter().map(|using| &using.viewer));
    assert_eq!(sites.connections_opened(), 1);
    sites.ask_again_now();
    time::timeout(ANSWERED_WITHIN, sites.changed())
        .await
        .unwrap();
    assert_eq!(sites.connections_opened(), 2);
    assert_eq!(
        shown(&sites.named(&uses)),
        [("zen/meet.example.org".into(), vec!["1".into()])]
    );
}
