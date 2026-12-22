use std::time::Duration;

use smoothie_fetch::http::HttpErr;
use smoothie_fetch::http::Request;

use crate::appstream;
use crate::appstream::Component;
use crate::appstream::Icon;
use crate::appstream::IconKind;
use crate::appstream::Image;
use crate::appstream::ImageKind;
use crate::appstream::Shot;
use crate::curated::CuratedApp;
use crate::curated::OwnText;

const METAINFO_MAX_BYTES: u64 = 1024 * 1024;
const METAINFO_MAX_TIME: Duration = Duration::from_secs(30);
const GONE_STATUSES: [u16; 2] = [404, 410];

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Written {
    App(Box<Component>),
    SourceBroken,
    Skipped,
}

enum Source {
    Read(Box<Component>),
    Broken,
    Unreachable,
}

#[must_use]
pub(crate) fn written_apps(apps: &[CuratedApp]) -> Vec<Written> {
    apps.iter().map(written).collect()
}

fn written(app: &CuratedApp) -> Written {
    let base = match app.from.as_deref().map(source) {
        None => Component::default(),
        Some(Source::Read(component)) => *component,
        Some(Source::Broken) => return Written::SourceBroken,
        Some(Source::Unreachable) if has_own_text(&app.own) => Component::default(),
        Some(Source::Unreachable) => return Written::Skipped,
    };
    Written::App(Box::new(laid_over(base, app)))
}

fn has_own_text(own: &OwnText) -> bool {
    own.name.is_some() && own.summary.is_some()
}

fn source(url: &str) -> Source {
    let fetched = Request::new(url, crate::AGENT)
        .https_only()
        .within(METAINFO_MAX_TIME)
        .up_to(METAINFO_MAX_BYTES)
        .get();
    let xml = match fetched {
        Ok(xml) => xml,
        Err(HttpErr::Status(status)) if GONE_STATUSES.contains(&status) => return Source::Broken,
        Err(error) => {
            log::warn!("app file {url}: {error}");
            return Source::Unreachable;
        }
    };
    match appstream::metainfo_app(&xml) {
        Ok(Some(component)) => Source::Read(Box::new(component)),
        Ok(None) => Source::Broken,
        Err(error) => {
            log::warn!("app file {url}: {error}");
            Source::Broken
        }
    }
}

fn replaced<T>(kept: &mut T, own: Option<&T>)
where
    T: Clone,
{
    if let Some(own) = own {
        own.clone_into(kept);
    }
}

fn replaced_list(kept: &mut Vec<String>, own: &[String]) {
    if !own.is_empty() {
        own.clone_into(kept);
    }
}

fn laid_over(mut component: Component, app: &CuratedApp) -> Component {
    let own = &app.own;
    app.app.clone_into(&mut component.id);
    component.packages = vec![app.package.clone()];
    component.releases.clear();
    replaced(&mut component.name, own.name.as_ref());
    replaced(&mut component.summary, own.summary.as_ref());
    if own.developer.is_some() {
        component.developer.clone_from(&own.developer);
    }
    if own.licence.is_some() {
        component.licence.clone_from(&own.licence);
    }
    if own.homepage.is_some() {
        component.homepage.clone_from(&own.homepage);
    }
    replaced_list(&mut component.description, &own.description);
    replaced_list(&mut component.categories, &own.categories);
    replaced_list(&mut component.keywords, &own.keywords);
    if let Some(icon) = &own.icon {
        component.icons = vec![Icon {
            kind: IconKind::Remote,
            width: 0,
            scale: 1,
            name: icon.clone(),
        }];
    }
    if !own.screenshots.is_empty() {
        component.screenshots = own.screenshots.iter().map(|url| shot(url)).collect();
    }
    component
}

fn shot(url: &str) -> Shot {
    Shot {
        images: vec![Image {
            kind: ImageKind::Source,
            width: 0,
            height: 0,
            url: url.to_owned(),
        }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appstream::Release;

    fn entry(own: OwnText) -> CuratedApp {
        CuratedApp {
            app: "net.example.Browser".to_owned(),
            package: "browser-bin".to_owned(),
            from: None,
            own,
        }
    }

    #[test]
    fn own_fields_win_and_the_rest_comes_from_the_apps_file() {
        let upstream = Component {
            id: "net.example.browser".to_owned(),
            name: "Browser".to_owned(),
            summary: "A browser".to_owned(),
            description: vec!["Browses.".to_owned()],
            screenshots: vec![shot("https://example.net/old.png")],
            releases: vec![Release::default()],
            ..Component::default()
        };
        let own = OwnText {
            summary: Some("Look at websites".to_owned()),
            icon: Some("https://example.net/icon.png".to_owned()),
            ..OwnText::default()
        };
        let written = laid_over(upstream, &entry(own));
        assert_eq!(written.id, "net.example.Browser");
        assert_eq!(written.packages, ["browser-bin"]);
        assert_eq!(written.name, "Browser");
        assert_eq!(written.summary, "Look at websites");
        assert_eq!(written.description, ["Browses."]);
        assert_eq!(written.screenshots, [shot("https://example.net/old.png")]);
        assert_eq!(written.icons[0].name, "https://example.net/icon.png");
        assert!(written.releases.is_empty());
    }

    #[test]
    fn own_screenshots_replace_the_apps_file_ones() {
        let upstream = Component {
            screenshots: vec![shot("https://example.net/old.png")],
            ..Component::default()
        };
        let own = OwnText {
            screenshots: vec!["https://example.net/new.png".to_owned()],
            ..OwnText::default()
        };
        let written = laid_over(upstream, &entry(own));
        assert_eq!(written.screenshots, [shot("https://example.net/new.png")]);
    }
}
